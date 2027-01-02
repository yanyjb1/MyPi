// SSE payload builders, dual tokenizers, and tail-only request inspection for the mock gateway.

use std::sync::OnceLock;

use serde_json::{Value, json};

use super::BenchFixtures;
use super::corpus::{CODE_BLOCKS, MD_BLOCKS};

const TAIL_BYTES: usize = 131_072;
const COMPACT_OUTPUT_CHARS: usize = 300;
const TURN_MAX_CHARS: usize = 200_000;
const MIN_HTTP_CHARS: usize = 2_000;
const ORCH_TURN_MAX_CHARS: usize = 10_000;
const MAX_CJK_LINE_CHARS: usize = 500;
const MAX_PARAGRAPH_LINES: usize = 200;
// 25 three-byte CJK scalars (75 UTF-8 bytes) so any char count slices cleanly at `n * 3`.
const CJK_UNIT: &str = "系统正在检查上下文结构并分析渲染路径与内存占用情况，";

// Plain-text orchestra response: up to `ORCH_TURN_MAX_CHARS` CJK chars of reasoning + content with real token counts.
pub(super) fn build_orch_chunks(body: &[u8], seq: u64) -> Vec<String> {
    let model = extract_model(body);
    let prompt_tokens = count_tokens_bytes(&model, body);
    build_final_text_sse(&model, seq, prompt_tokens, ORCH_TURN_MAX_CHARS, 6, 10)
}

pub(super) fn build_tui_chunks(body: &[u8], seq: u64, fixtures: &BenchFixtures) -> Vec<String> {
    let model = extract_model(body);
    let prompt_tokens = count_tokens_bytes(&model, body);
    let tail = tail_str(body);
    let last_role = find_last_role(tail);
    let is_compact = last_role == "user" && is_compaction_tail(tail);

    if is_compact {
        build_compact_sse(&model, seq, prompt_tokens)
    } else if last_role == "user" {
        let budget = parse_user_tool_budget(tail);
        let step_cap = TURN_MAX_CHARS / (budget + 1);
        if budget == 0 {
            build_final_text_sse(&model, seq, prompt_tokens, step_cap, 64, 96)
        } else {
            build_tool_call_sse(&model, seq, prompt_tokens, fixtures, budget - 1, step_cap)
        }
    } else if last_role == "tool" {
        let (step_cap, rem) = parse_tool_call_state(tail);
        if rem == 0 {
            build_final_text_sse(&model, seq, prompt_tokens, step_cap, 64, 96)
        } else if let Some(path) = last_read_fixture_path(tail, fixtures) {
            build_splice_after_read_sse(&model, seq, prompt_tokens, &path, rem - 1, step_cap)
        } else {
            build_tool_call_sse(&model, seq, prompt_tokens, fixtures, rem - 1, step_cap)
        }
    } else {
        build_final_text_sse(&model, seq, prompt_tokens, TURN_MAX_CHARS, 64, 96)
    }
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

fn find_last_role(tail: &str) -> &str {
    let mut best: Option<(usize, &str)> = None;
    for needle in ["\"role\":\"", "\"role\": \""] {
        if let Some(pos) = tail.rfind(needle) {
            let rest = &tail[pos + needle.len()..];
            if let Some(end) = rest.find('"')
                && best.is_none_or(|(p, _)| pos > p)
            {
                best = Some((pos, &rest[..end]));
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

fn last_read_fixture_path(tail: &str, fixtures: &BenchFixtures) -> Option<String> {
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
    for f in &fixtures.txt {
        if window.contains(f.as_str()) {
            return Some(f.clone());
        }
    }
    None
}

fn sse_data(v: Value) -> String {
    format!("data: {v}\n\n")
}

fn usage_chunk(model: &str, prompt: u64, completion: u64) -> String {
    sse_data(json!({
        "id": "bench",
        "object": "chat.completion.chunk",
        "model": model,
        "choices": [],
        "usage": {
            "prompt_tokens": prompt,
            "completion_tokens": completion,
            "total_tokens": prompt + completion,
            "prompt_tokens_details": { "cached_tokens": 0 }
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

fn build_compact_sse(model: &str, seq: u64, prompt: u64) -> Vec<String> {
    let prefix = format!("COMPACT_SUMMARY_{seq:06}: ");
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
        usage_chunk(model, prompt, comp),
    ]
}

fn build_tool_call_sse(
    model: &str,
    seq: u64,
    prompt: u64,
    fixtures: &BenchFixtures,
    rem: usize,
    step_cap: usize,
) -> Vec<String> {
    let think = gen_cjk_paragraphs(seq ^ 0xA1B2_C3D4_E5F6_0123, step_cap, false);
    let (name, args) = match seq % 4 {
        0 => {
            let queries = [
                "HistoryZone",
                "HistoryZone::render",
                "Structure",
                "TreeZone",
                "BenchState::step",
                "bench_fn",
            ];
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
            let round = (seq as usize) / 4;
            match round % 3 {
                1 if !fixtures.rs_hubs.is_empty() => {
                    let hub = &fixtures.rs_hubs[(round / 3) % fixtures.rs_hubs.len()];
                    (
                        "read",
                        json!({
                            "intent": "Reading bench Rust hub module",
                            "files": [{"path": hub}]
                        })
                        .to_string(),
                    )
                }
                2 if !fixtures.rs_files.is_empty() => {
                    let file = &fixtures.rs_files[(round / 3) % fixtures.rs_files.len()];
                    (
                        "read",
                        json!({
                            "intent": "Reading bench Rust skeleton",
                            "files": [{"path": format!("{file}:!skeleton")}]
                        })
                        .to_string(),
                    )
                }
                _ => {
                    let path = fixtures
                        .txt
                        .get((seq as usize) % fixtures.txt.len().max(1))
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
            }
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
    let mut chunks = Vec::with_capacity(36);
    if !think.is_empty() {
        push_delta_chunks(
            &mut chunks,
            "r",
            "reasoning_content",
            &think,
            seq ^ 0x3C6E_F372_FE94_F82B,
            32,
        );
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
    chunks.push(usage_chunk(model, prompt, comp));
    chunks
}

fn build_splice_after_read_sse(
    model: &str,
    seq: u64,
    prompt: u64,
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
        usage_chunk(model, prompt, comp),
    ]
}

// Build mixed Markdown prose, tables, inline styles, and fenced multi-language code blocks within `max_chars`.
fn gen_markdown_body(seed: u64, max_chars: usize) -> String {
    if max_chars < 200 {
        return gen_cjk_paragraphs(seed, max_chars, true);
    }
    let mut rng = seed.wrapping_mul(0xD1B5_4A32_D192_ED03).wrapping_add(1);
    let mut out = String::with_capacity(max_chars.min(32_768));
    let mut remaining = max_chars;
    let pool = cjk_pool();
    let mut step = 0usize;
    while remaining > 0 {
        let pick = if step % 3 == 0 {
            let idx = (next_rand(&mut rng) % MD_BLOCKS.len() as u64) as usize;
            Some(MD_BLOCKS[idx])
        } else if step % 3 == 1 {
            let idx = (next_rand(&mut rng) % CODE_BLOCKS.len() as u64) as usize;
            Some(CODE_BLOCKS[idx])
        } else {
            None
        };
        if !out.is_empty() {
            if remaining <= 2 {
                break;
            }
            out.push_str("\n\n");
            remaining -= 2;
        }
        if let Some(block) = pick {
            let len = block.chars().count();
            if len <= remaining {
                out.push_str(block);
                remaining -= len;
                step += 1;
                continue;
            }
        }
        let wanted = (next_rand(&mut rng) % MAX_CJK_LINE_CHARS as u64 + 1) as usize;
        let chars = wanted.min(remaining);
        let offset_chars = (next_rand(&mut rng) % 25) as usize;
        let start = offset_chars * 3;
        let end = start + chars * 3;
        out.push_str(&pool[start..end]);
        remaining -= chars;
        step += 1;
    }
    if out.is_empty() {
        "完成。".to_string()
    } else {
        out
    }
}

// Slice a streamed delta across mixed chunk sizes (2..8 char tokens, 16..64 char phrases, 200..800 char paragraphs, and 2000..8000 char bursts) while preserving the full text.
fn push_delta_chunks(
    out: &mut Vec<String>,
    id: &str,
    field: &str,
    text: &str,
    seed: u64,
    max_chunks: usize,
) {
    if text.is_empty() {
        return;
    }
    let mut rng = seed ^ 0x517C_C1B7_2722_0A95;
    let mut pos = 0usize;
    let mut left = max_chunks.max(1);
    while pos < text.len() {
        let end = if left == 1 {
            text.len()
        } else {
            let tier = next_rand(&mut rng) % 100;
            let chars_wanted = if tier < 40 {
                1 + (next_rand(&mut rng) % 4) as usize
            } else if tier < 70 {
                5 + (next_rand(&mut rng) % 8) as usize
            } else if tier < 85 {
                16 + (next_rand(&mut rng) % 49) as usize
            } else if tier < 95 {
                200 + (next_rand(&mut rng) % 601) as usize
            } else {
                2000 + (next_rand(&mut rng) % 6001) as usize
            };
            text[pos..]
                .char_indices()
                .nth(chars_wanted)
                .map(|(off, _)| pos + off)
                .unwrap_or(text.len())
        };
        out.push(sse_data(json!({
            "id": id,
            "choices": [{ "index": 0, "delta": { field: &text[pos..end] } }]
        })));
        pos = end;
        left -= 1;
    }
}

fn build_final_text_sse(
    model: &str,
    seq: u64,
    prompt: u64,
    step_cap: usize,
    think_chunks: usize,
    body_chunks: usize,
) -> Vec<String> {
    let half = (step_cap / 2).max(1);
    let body_cap = half.max(MIN_HTTP_CHARS);
    let think = gen_cjk_paragraphs(seq ^ 0x1122_3344_5566_7788, half, false);
    let body = gen_markdown_body(seq ^ 0x8877_6655_4433_2211, body_cap);
    let comp = if think.is_empty() {
        count_tokens(model, &body)
    } else {
        count_tokens(model, &think) + count_tokens(model, &body)
    };
    let mut chunks = Vec::with_capacity(think_chunks + body_chunks + 2);
    if !think.is_empty() {
        push_delta_chunks(
            &mut chunks,
            "f",
            "reasoning_content",
            &think,
            seq ^ 0x9E37_79B9_7F4A_7C15,
            think_chunks,
        );
    }
    push_delta_chunks(
        &mut chunks,
        "f",
        "content",
        &body,
        seq ^ 0xBF58_476D_1CE4_E5B9,
        body_chunks,
    );
    chunks.push(sse_data(
        json!({"id": "f", "choices": [{"index": 0, "delta": {}, "finish_reason": "stop"}]}),
    ));
    chunks.push(usage_chunk(model, prompt, comp));
    chunks
}
