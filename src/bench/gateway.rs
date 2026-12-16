// Zero-latency local OpenAI-compatible mock gateway with keep-alive, 4KB prefix caching, dual tokenizers, and tail-only parsing.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

const CACHE_TTL: Duration = Duration::from_secs(300);
const CACHE_BLOCK: usize = 4096;
const TAIL_BYTES: usize = 131_072;
const COMPACT_OUTPUT_CHARS: usize = 2000;
const TURN_MAX_CHARS: usize = 200_000;
const MAX_CJK_LINE_CHARS: usize = 500;
const MAX_PARAGRAPH_LINES: usize = 200;
// 25 three-byte CJK scalars (75 UTF-8 bytes) so any char count slices cleanly at `n * 3`.
const CJK_UNIT: &str = "系统正在检查上下文结构并分析渲染路径与内存占用情况，";

pub(crate) struct Gateway {
    pub url: String,
    pub requests: Arc<AtomicU64>,
    pub cache_hits: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    addr: std::net::SocketAddr,
}

impl Gateway {
    pub fn start(fixture_files: Vec<String>) -> anyhow::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let requests = Arc::new(AtomicU64::new(0));
        let cache_hits = Arc::new(AtomicU64::new(0));
        let cache: Arc<Mutex<HashMap<u64, Instant>>> = Arc::new(Mutex::new(HashMap::new()));
        let fixtures = Arc::new(fixture_files);

        let stop_bg = Arc::clone(&stop);
        let req_bg = Arc::clone(&requests);
        let hit_bg = Arc::clone(&cache_hits);
        std::thread::Builder::new()
            .name("bench-gateway".to_string())
            .spawn(move || {
                while !stop_bg.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let reqs = Arc::clone(&req_bg);
                            let hits = Arc::clone(&hit_bg);
                            let cache = Arc::clone(&cache);
                            let files = Arc::clone(&fixtures);
                            let _ = std::thread::Builder::new()
                                .name("bench-gw-conn".to_string())
                                .spawn(move || {
                                    let _ = handle_conn(stream, reqs, hits, cache, files);
                                });
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(1));
                        }
                        Err(_) => break,
                    }
                }
            })?;

        Ok(Self {
            url: format!("http://{addr}/v1"),
            requests,
            cache_hits,
            stop,
            addr,
        })
    }

    pub fn stop(self) {
        self.stop.store(true, Ordering::Release);
        let _ = TcpStream::connect(self.addr);
    }
}

fn handle_conn(
    stream: TcpStream,
    requests: Arc<AtomicU64>,
    cache_hits: Arc<AtomicU64>,
    cache: Arc<Mutex<HashMap<u64, Instant>>>,
    fixtures: Arc<Vec<String>>,
) -> anyhow::Result<()> {
    stream.set_nodelay(true)?;
    stream.set_nonblocking(false)?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut writer = stream;

    loop {
        let Some((body, keep_alive)) = read_http_request(&mut reader)? else {
            return Ok(());
        };
        let seq = requests.fetch_add(1, Ordering::Relaxed) + 1;
        let model = extract_model(&body);
        let prompt_tokens = count_tokens_bytes(&model, &body);

        let cached_tokens = check_prefix_cache(&cache, &body, prompt_tokens);
        if cached_tokens > 0 {
            cache_hits.fetch_add(1, Ordering::Relaxed);
        }

        let tail = tail_str(&body);
        let last_role = find_last_role(tail);
        let is_compact = last_role == "user" && is_compaction_tail(tail);

        let chunks = if is_compact {
            build_compact_sse(&model, seq, prompt_tokens, cached_tokens)
        } else if last_role == "user" {
            let budget = parse_user_tool_budget(tail);
            let step_cap = TURN_MAX_CHARS / (budget + 1);
            if budget == 0 {
                build_final_text_sse(&model, seq, prompt_tokens, cached_tokens, step_cap)
            } else {
                build_tool_call_sse(
                    &model,
                    seq,
                    prompt_tokens,
                    cached_tokens,
                    &fixtures,
                    budget - 1,
                    step_cap,
                )
            }
        } else if last_role == "tool" {
            let (step_cap, rem) = parse_tool_call_state(tail);
            if rem == 0 {
                build_final_text_sse(&model, seq, prompt_tokens, cached_tokens, step_cap)
            } else if let Some(path) = last_read_fixture_path(tail, &fixtures) {
                build_splice_after_read_sse(
                    &model,
                    seq,
                    prompt_tokens,
                    cached_tokens,
                    &path,
                    rem - 1,
                    step_cap,
                )
            } else {
                build_tool_call_sse(
                    &model,
                    seq,
                    prompt_tokens,
                    cached_tokens,
                    &fixtures,
                    rem - 1,
                    step_cap,
                )
            }
        } else {
            build_final_text_sse(&model, seq, prompt_tokens, cached_tokens, TURN_MAX_CHARS)
        };

        let payload_cap: usize = chunks.iter().map(String::len).sum::<usize>() + 16;
        let mut payload = String::with_capacity(payload_cap);
        for chunk in chunks {
            payload.push_str(&chunk);
        }
        payload.push_str("data: [DONE]\n\n");

        let conn_hdr = if keep_alive { "keep-alive" } else { "close" };
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nContent-Length: {}\r\nConnection: {}\r\n\r\n",
            payload.len(),
            conn_hdr
        );
        writer.write_all(header.as_bytes())?;
        writer.write_all(payload.as_bytes())?;
        writer.flush()?;
        if !keep_alive {
            return Ok(());
        }
    }
}

fn read_http_request(reader: &mut BufReader<TcpStream>) -> anyhow::Result<Option<(Vec<u8>, bool)>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let mut content_len: usize = 0;
    let mut chunked = false;
    let mut keep_alive = !line.contains("HTTP/1.0");
    loop {
        line.clear();
        if reader.read_line(&mut line)? == 0 {
            break;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() {
            break;
        }
        if let Some((k, v)) = trimmed.split_once(':') {
            if k.eq_ignore_ascii_case("content-length") {
                content_len = v.trim().parse().unwrap_or(0);
            } else if k.eq_ignore_ascii_case("transfer-encoding")
                && v.to_ascii_lowercase().contains("chunked")
            {
                chunked = true;
            } else if k.eq_ignore_ascii_case("connection") {
                let lower = v.to_ascii_lowercase();
                if lower.contains("close") {
                    keep_alive = false;
                } else if lower.contains("keep-alive") {
                    keep_alive = true;
                }
            }
        }
    }
    if chunked {
        let mut out = Vec::new();
        loop {
            line.clear();
            reader.read_line(&mut line)?;
            let sz = usize::from_str_radix(line.trim(), 16).unwrap_or(0);
            if sz == 0 {
                line.clear();
                let _ = reader.read_line(&mut line);
                break;
            }
            let mut buf = vec![0u8; sz];
            reader.read_exact(&mut buf)?;
            out.extend_from_slice(&buf);
            line.clear();
            let _ = reader.read_line(&mut line);
        }
        return Ok(Some((out, keep_alive)));
    }
    let mut buf = vec![0u8; content_len];
    if content_len > 0 {
        reader.read_exact(&mut buf)?;
    }
    Ok(Some((buf, keep_alive)))
}

fn extract_model(body: &[u8]) -> String {
    let head = head_str(body, 512);
    for needle in ["\"model\":\"", "\"model\": \""] {
        if let Some(pos) = head.find(needle) {
            let rest = &head[pos + needle.len()..];
            if let Some(end) = rest.find('"') {
                return rest[..end].to_string();
            }
        }
    }
    "bench-utf8".to_string()
}

fn head_str(body: &[u8], max: usize) -> &str {
    let mut end = body.len().min(max);
    while end > 0 && std::str::from_utf8(&body[..end]).is_err() {
        end -= 1;
    }
    std::str::from_utf8(&body[..end]).unwrap_or("")
}

fn tail_str(body: &[u8]) -> &str {
    let mut start = body.len().saturating_sub(TAIL_BYTES);
    while start < body.len() && (body[start] & 0b1100_0000) == 0b1000_0000 {
        start += 1;
    }
    let raw = std::str::from_utf8(&body[start..]).unwrap_or("");
    // Strip trailing top-level keys (`model`, `stream`, `tools`) that follow the `messages` array in sorted JSON.
    let end = raw
        .rfind("],\"model\"")
        .or_else(|| raw.rfind("], \"model\""))
        .or_else(|| raw.rfind("],\"tools\""))
        .or_else(|| raw.rfind("], \"tools\""))
        .or_else(|| raw.rfind("],\"stream\""))
        .or_else(|| raw.rfind("], \"stream\""))
        .unwrap_or(raw.len());
    &raw[..end]
}

fn count_tokens(model: &str, text: &str) -> u64 {
    if model.contains("bytes") {
        (text.len() as u64 / 3).max(1)
    } else {
        (text.chars().count() as u64).max(1)
    }
}

fn count_tokens_bytes(model: &str, body: &[u8]) -> u64 {
    if model.contains("bytes") {
        (body.len() as u64 / 3).max(1)
    } else {
        // Count UTF-8 leading bytes (valid JSON is UTF-8, so leading bytes == Unicode scalar count).
        let chars = body
            .iter()
            .filter(|&&b| (b & 0b1100_0000) != 0b1000_0000)
            .count() as u64;
        chars.max(1)
    }
}

fn fnv1a_step(mut h: u64, bytes: &[u8]) -> u64 {
    let mut chunks = bytes.chunks_exact(8);
    for chunk in &mut chunks {
        let word = u64::from_le_bytes(chunk.try_into().unwrap());
        h ^= word;
        h = h.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    for &b in chunks.remainder() {
        h ^= b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

// Fixed 4KB rolling prefix cache with 5-minute TTL so growing conversations hit cached history blocks.
fn check_prefix_cache(
    cache: &Mutex<HashMap<u64, Instant>>,
    body: &[u8],
    prompt_tokens: u64,
) -> u64 {
    let blocks = body.len() / CACHE_BLOCK;
    if blocks == 0 {
        return 0;
    }
    let now = Instant::now();
    let mut hashes = Vec::with_capacity(blocks);
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for i in 0..blocks {
        let lo = i * CACHE_BLOCK;
        h = fnv1a_step(h, &body[lo..lo + CACHE_BLOCK]);
        hashes.push(h);
    }
    let mut guard = cache.lock().unwrap_or_else(|e| e.into_inner());
    if guard.len() > 20_000 {
        guard.retain(|_, ts| now.saturating_duration_since(*ts) < CACHE_TTL);
    }
    let mut matched = 0usize;
    let mut still_hitting = true;
    for key in hashes {
        if still_hitting {
            if let Some(ts) = guard.get(&key)
                && now.saturating_duration_since(*ts) < CACHE_TTL
            {
                matched += 1;
            } else {
                still_hitting = false;
            }
        }
        guard.insert(key, now);
    }
    if matched == 0 {
        return 0;
    }
    let matched_bytes = (matched * CACHE_BLOCK) as u128;
    let total_bytes = body.len().max(1) as u128;
    ((matched_bytes * prompt_tokens as u128) / total_bytes) as u64
}

fn find_last_role(tail: &str) -> &str {
    let mut best: Option<(usize, &str)> = None;
    for needle in ["\"role\":\"", "\"role\": \""] {
        if let Some(pos) = tail.rfind(needle) {
            let rest = &tail[pos + needle.len()..];
            if let Some(end) = rest.find('"') {
                if best.is_none_or(|(p, _)| pos > p) {
                    best = Some((pos, &rest[..end]));
                }
            }
        }
    }
    best.map(|(_, role)| role).unwrap_or("user")
}

fn last_message_slice(tail: &str) -> &str {
    // JSON keys may be sorted alphabetically (`{"content":...,"role":"user"}`), so back up to the enclosing `{`.
    let Some(role_pos) = tail.rfind("\"role\"") else {
        return tail;
    };
    let start = tail[..role_pos].rfind('{').unwrap_or(role_pos);
    &tail[start..]
}

fn is_compaction_tail(tail: &str) -> bool {
    let slice = last_message_slice(tail);
    if slice.contains("[tools=") {
        return false;
    }
    let lower = slice.to_ascii_lowercase();
    lower.contains("compact") || lower.contains("summarize") || slice.contains("压缩")
}

fn parse_user_tool_budget(tail: &str) -> usize {
    let slice = last_message_slice(tail);
    let Some(pos) = slice.rfind("[tools=") else {
        return 0;
    };
    let rest = &slice[pos + 7..];
    let end = rest.find(']').unwrap_or(rest.len());
    rest[..end].trim().parse::<usize>().unwrap_or(0)
}

fn parse_tool_call_state(tail: &str) -> (usize, usize) {
    let mut best: Option<(usize, &str)> = None;
    for needle in ["\"tool_call_id\":\"", "\"tool_call_id\": \""] {
        if let Some(pos) = tail.rfind(needle) {
            let rest = &tail[pos + needle.len()..];
            if let Some(end) = rest.find('"')
                && best.is_none_or(|(p, _)| pos > p)
            {
                best = Some((pos, &rest[..end]));
            }
        }
    }
    let Some((_, id)) = best else {
        return (TURN_MAX_CHARS, 0);
    };
    let rem = id
        .rfind("_rem_")
        .and_then(|pos| id[pos + 5..].parse::<usize>().ok())
        .unwrap_or(0);
    let cap = id
        .rfind("_cap_")
        .and_then(|pos| {
            let rest = &id[pos + 5..];
            let end = rest.find('_').unwrap_or(rest.len());
            rest[..end].parse::<usize>().ok()
        })
        .unwrap_or(TURN_MAX_CHARS);
    (cap, rem)
}

fn last_read_fixture_path(tail: &str, fixtures: &[String]) -> Option<String> {
    let last_name_pos = tail
        .rfind("\"name\":\"read\"")
        .or_else(|| tail.rfind("\"name\": \"read\""))?;
    let any_name_pos = tail.rfind("\"name\":")?;
    if any_name_pos > last_name_pos {
        return None;
    }
    let mut lo = last_name_pos.saturating_sub(256);
    while lo > 0 && !tail.is_char_boundary(lo) {
        lo -= 1;
    }
    let mut hi = (last_name_pos + 256).min(tail.len());
    while hi < tail.len() && !tail.is_char_boundary(hi) {
        hi += 1;
    }
    let window = &tail[lo..hi];
    for f in fixtures {
        if window.contains(f.as_str()) {
            return Some(f.clone());
        }
    }
    fixtures
        .first()
        .cloned()
        .or_else(|| Some("fixture_0.txt".to_string()))
}

fn sse_data(v: Value) -> String {
    format!("data: {v}\n\n")
}

fn usage_chunk(model: &str, prompt: u64, completion: u64, cached: u64) -> String {
    sse_data(json!({
        "id": "bench",
        "object": "chat.completion.chunk",
        "model": model,
        "choices": [],
        "usage": {
            "prompt_tokens": prompt,
            "completion_tokens": completion,
            "total_tokens": prompt + completion,
            "prompt_tokens_details": { "cached_tokens": cached }
        }
    }))
}

fn cjk_pool() -> &'static str {
    static POOL: OnceLock<String> = OnceLock::new();
    POOL.get_or_init(|| CJK_UNIT.repeat(84))
}

fn next_rand(state: &mut u64) -> u64 {
    let mut x = *state;
    if x == 0 {
        x = 0x9e37_79b9_7f4a_7c15;
    }
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *state = x;
    x
}

// Generate 0..=200 lines of CJK paragraphs, each line up to 500 CJK chars, capped at `max_chars` total.
fn gen_cjk_paragraphs(seed: u64, max_chars: usize, non_empty: bool) -> String {
    if max_chars == 0 {
        return if non_empty {
            "完成。".to_string()
        } else {
            String::new()
        };
    }
    let mut rng = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15).wrapping_add(1);
    let max_lines = (max_chars / 100).clamp(1, MAX_PARAGRAPH_LINES);
    let lines = (next_rand(&mut rng) % (max_lines as u64 + 1)) as usize;
    if lines == 0 {
        return if non_empty {
            "完成。".to_string()
        } else {
            String::new()
        };
    }
    let pool = cjk_pool();
    let mut out = String::with_capacity((lines * 768).min(max_chars * 3 + lines));
    let mut remaining = max_chars;
    for idx in 0..lines {
        if remaining == 0 {
            break;
        }
        if idx > 0 {
            out.push('\n');
        }
        let wanted = (next_rand(&mut rng) % MAX_CJK_LINE_CHARS as u64 + 1) as usize;
        let chars = wanted.min(remaining);
        let offset_chars = (next_rand(&mut rng) % 25) as usize;
        let start = offset_chars * 3;
        let end = start + chars * 3;
        out.push_str(&pool[start..end]);
        remaining -= chars;
    }
    out
}

fn build_compact_sse(model: &str, seq: u64, prompt: u64, cached: u64) -> Vec<String> {
    let prefix = format!("COMPACT_SUMMARY_FIXED_LEN_{seq:06}: ");
    let prefix_chars = prefix.chars().count();
    let pad_chars = COMPACT_OUTPUT_CHARS.saturating_sub(prefix_chars);
    let pool = cjk_pool();
    let mut text = String::with_capacity(prefix.len() + pad_chars * 3);
    text.push_str(&prefix);
    text.push_str(&pool[..pad_chars * 3]);
    let comp = count_tokens(model, &text);
    vec![
        sse_data(json!({"id": "c", "choices": [{"index": 0, "delta": {"content": text}}]})),
        sse_data(
            json!({"id": "c", "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}]}),
        ),
        usage_chunk(model, prompt, comp, cached),
    ]
}

fn build_tool_call_sse(
    model: &str,
    seq: u64,
    prompt: u64,
    cached: u64,
    fixtures: &[String],
    rem: usize,
    step_cap: usize,
) -> Vec<String> {
    let think = gen_cjk_paragraphs(seq ^ 0xA1B2_C3D4_E5F6_0123, step_cap, false);
    let (name, args) = match seq % 4 {
        0 => {
            let queries = ["HistoryZone", "Structure", "TreeZone", "bench_fn"];
            let query = queries[(seq as usize / 4) % queries.len()];
            (
                "grep",
                json!({"intent": "Searching bench workspace", "query": query}).to_string(),
            )
        }
        1 => {
            #[cfg(windows)]
            let cmd = "Get-ChildItem | Select-Object -First 8";
            #[cfg(not(windows))]
            let cmd = "printf 'line_%03d: %s\\n' 1 alpha 2 beta 3 gamma 4 delta 5 epsilon";
            (
                "shell",
                json!({"intent": "Running bench shell command", "command": cmd}).to_string(),
            )
        }
        2 => {
            let path = fixtures
                .get((seq as usize) % fixtures.len().max(1))
                .cloned()
                .unwrap_or_else(|| "fixture_0.txt".to_string());
            (
                "read",
                json!({
                    "intent": "Reading bench fixture file",
                    "files": [{"path": path, "start": "1", "limit": "40"}]
                })
                .to_string(),
            )
        }
        _ => (
            "todo",
            json!({
                "intent": "Updating bench checklist",
                "type": "set",
                "items": [format!("bench task {seq}"), "verify render p99"]
            })
            .to_string(),
        ),
    };
    let call_id = format!("call_{seq}_cap_{step_cap}_rem_{rem}");
    let comp = if think.is_empty() {
        count_tokens(model, &args)
    } else {
        count_tokens(model, &think) + count_tokens(model, &args)
    };
    let mut chunks = Vec::with_capacity(3);
    if !think.is_empty() {
        chunks.push(sse_data(
            json!({"id": "r", "choices": [{"index": 0, "delta": {"reasoning_content": think}}]}),
        ));
    }
    chunks.push(sse_data(json!({
        "id": "r",
        "choices": [{
            "index": 0,
            "delta": {
                "tool_calls": [{
                    "index": 0,
                    "id": call_id,
                    "type": "function",
                    "function": { "name": name, "arguments": args }
                }]
            },
            "finish_reason": "tool_calls"
        }]
    })));
    chunks.push(usage_chunk(model, prompt, comp, cached));
    chunks
}

fn build_splice_after_read_sse(
    model: &str,
    seq: u64,
    prompt: u64,
    cached: u64,
    path: &str,
    rem: usize,
    step_cap: usize,
) -> Vec<String> {
    let line_no = ((seq % 20) + 1) as usize;
    let anchor = format!("{line_no} L{line_no:04}");
    let parity = if line_no % 2 == 0 { "even" } else { "odd" };
    let replacement = format!("L{line_no:04} {parity}_updated_seq_{seq}");
    let args = json!({
        "intent": "Splicing bench fixture line",
        "path": path,
        "edits": [{"start": anchor, "end": anchor, "new": replacement}]
    })
    .to_string();
    let call_id = format!("call_splice_{seq}_cap_{step_cap}_rem_{rem}");
    let comp = count_tokens(model, &args);
    vec![
        sse_data(json!({
            "id": "s",
            "choices": [{
                "index": 0,
                "delta": {
                    "tool_calls": [{
                        "index": 0,
                        "id": call_id,
                        "type": "function",
                        "function": { "name": "splice", "arguments": args }
                    }]
                },
                "finish_reason": "tool_calls"
            }]
        })),
        usage_chunk(model, prompt, comp, cached),
    ]
}

fn build_final_text_sse(
    model: &str,
    seq: u64,
    prompt: u64,
    cached: u64,
    step_cap: usize,
) -> Vec<String> {
    let half = (step_cap / 2).max(1);
    let think = gen_cjk_paragraphs(seq ^ 0x1122_3344_5566_7788, half, false);
    let body = gen_cjk_paragraphs(seq ^ 0x8877_6655_4433_2211, half, true);
    let comp = if think.is_empty() {
        count_tokens(model, &body)
    } else {
        count_tokens(model, &think) + count_tokens(model, &body)
    };
    let mut chunks = Vec::with_capacity(4);
    if !think.is_empty() {
        chunks.push(sse_data(
            json!({"id": "f", "choices": [{"index": 0, "delta": {"reasoning_content": think}}]}),
        ));
    }
    chunks.push(sse_data(
        json!({"id": "f", "choices": [{"index": 0, "delta": {"content": body}}]}),
    ));
    chunks.push(sse_data(
        json!({"id": "f", "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}]}),
    ));
    chunks.push(usage_chunk(model, prompt, comp, cached));
    chunks
}
