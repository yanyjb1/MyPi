// Mock HTTP listener, keep-alive request reader, and chunked SSE writer.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use super::sse;

#[derive(Debug, Default, Clone)]
pub(crate) struct BenchFixtures {
    pub txt: Vec<String>,
    pub rs_hubs: Vec<String>,
    pub rs_files: Vec<String>,
}

pub(crate) struct Gateway {
    pub url: String,
    pub requests: Arc<AtomicU64>,
    stop: Arc<AtomicBool>,
    addr: std::net::SocketAddr,
}

impl Gateway {
    pub fn start(fixture_files: BenchFixtures) -> anyhow::Result<Self> {
        Self::bind(false, fixture_files)
    }

    // Plain-text-only gateway for orchestra bench: real prompt token counts and heavy CJK replies, no tool calls.
    pub fn start_plain_text() -> anyhow::Result<Self> {
        Self::bind(true, BenchFixtures::default())
    }

    fn bind(plain: bool, fixture_files: BenchFixtures) -> anyhow::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        listener.set_nonblocking(true)?;
        let stop = Arc::new(AtomicBool::new(false));
        let requests = Arc::new(AtomicU64::new(0));
        let fixtures = Arc::new(fixture_files);

        let stop_bg = Arc::clone(&stop);
        let req_bg = Arc::clone(&requests);
        std::thread::Builder::new()
            .name("bench-gateway".to_string())
            .spawn(move || {
                while !stop_bg.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let reqs = Arc::clone(&req_bg);
                            let files = Arc::clone(&fixtures);
                            let _ = std::thread::Builder::new()
                                .name("bench-gw-conn".to_string())
                                .spawn(move || {
                                    let _ = handle_conn(stream, reqs, files, plain);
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
    fixtures: Arc<BenchFixtures>,
    plain: bool,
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

        let conn_hdr = if keep_alive { "keep-alive" } else { "close" };
        let header = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nTransfer-Encoding: chunked\r\nConnection: {conn_hdr}\r\n\r\n"
        );
        writer.write_all(header.as_bytes())?;

        let chunks = if plain {
            sse::build_orch_chunks(&body, seq)
        } else {
            sse::build_tui_chunks(&body, seq, &fixtures)
        };
        writer.flush()?;
        for chunk in &chunks {
            write_chunk(&mut writer, chunk.as_bytes())?;
            writer.flush()?;
        }
        write_chunk(&mut writer, b"data: [DONE]\n\n")?;
        writer.write_all(b"0\r\n\r\n")?;
        writer.flush()?;

        if !keep_alive {
            return Ok(());
        }
    }
}

fn write_chunk(writer: &mut TcpStream, data: &[u8]) -> anyhow::Result<()> {
    writer.write_all(format!("{:x}\r\n", data.len()).as_bytes())?;
    writer.write_all(data)?;
    writer.write_all(b"\r\n")?;
    Ok(())
}

// Read one HTTP request and retain its body for token counting and SSE generation.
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
            let start = out.len();
            out.resize(start + sz, 0);
            reader.read_exact(&mut out[start..])?;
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
