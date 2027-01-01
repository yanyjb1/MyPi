// Minimal local HTTP/1.1 request reader, response writer, and SSE stream helpers.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;

use serde_json::Value;

// One HTTP/1.1 request parsed off a local TCP stream.
pub struct ServerRequest {
    pub method: String,
    pub path: String,
    pub query: Option<String>,
    heads: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl ServerRequest {
    // One header value, matched by its lowercased name.
    pub fn head(&self, name: &str) -> Option<&str> {
        self.heads
            .iter()
            .find(|(held, _)| held == name)
            .map(|(_, value)| value.as_str())
    }

    // Whether the client asked to keep the connection open.
    pub fn keep_alive(&self) -> bool {
        !matches!(self.head("connection"), Some(v) if v.eq_ignore_ascii_case("close"))
    }

    // Whether this request asks to upgrade to WebSocket.
    pub fn is_websocket(&self) -> bool {
        self.head("upgrade")
            .map(|v| v.eq_ignore_ascii_case("websocket"))
            .unwrap_or(false)
    }

    // Non-empty query parameter value by exact key.
    pub fn query_param(&self, key: &str) -> Option<&str> {
        let query = self.query.as_deref()?;
        for pair in query.split('&') {
            if let Some((k, v)) = pair.split_once('=')
                && k == key
                && !v.is_empty()
            {
                return Some(v);
            }
        }
        None
    }

    // Parsed `usize` query parameter by exact key.
    pub fn query_usize(&self, key: &str) -> Option<usize> {
        self.query_param(key).and_then(|v| v.parse().ok())
    }
}

const MAX_LINE: usize = 16 * 1024;
const MAX_HEADS: usize = 128;

fn read_bounded_line(reader: &mut BufReader<TcpStream>) -> std::io::Result<String> {
    let mut line = String::new();
    let read = reader
        .by_ref()
        .take((MAX_LINE + 1) as u64)
        .read_line(&mut line)?;
    if read > MAX_LINE {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "header line over the limit",
        ));
    }
    Ok(line)
}

// Read one HTTP/1.1 request off the buffered reader, rejecting bodies above `max_body`.
pub fn read_request(
    reader: &mut BufReader<TcpStream>,
    max_body: usize,
) -> std::io::Result<ServerRequest> {
    let start = read_bounded_line(reader)?;
    if start.is_empty() {
        return Err(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "closed before a request",
        ));
    }
    let mut parts = start.trim_end().split_whitespace();
    let method = parts.next().unwrap_or_default().to_string();
    let target = parts.next().unwrap_or_default().to_string();
    let (path, query) = match target.split_once('?') {
        Some((p, q)) => (p.to_string(), Some(q.to_string())),
        None => (target, None),
    };
    let mut heads = Vec::new();
    let mut length = 0usize;
    loop {
        let line = read_bounded_line(reader)?;
        if line.is_empty() {
            break;
        }
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if heads.len() >= MAX_HEADS {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                "too many headers",
            ));
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        let name = name.trim().to_ascii_lowercase();
        let value = value.trim().to_string();
        if name == "content-length" {
            length = value.parse().map_err(|_| {
                std::io::Error::new(std::io::ErrorKind::InvalidData, "invalid content-length")
            })?;
        }
        heads.push((name, value));
    }
    if length > max_body {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "body over the limit",
        ));
    }
    let mut body = vec![0u8; length];
    if !body.is_empty() {
        reader.read_exact(&mut body)?;
    }
    Ok(ServerRequest {
        method,
        path,
        query,
        heads,
        body,
    })
}

// Write one complete HTTP/1.1 response.
pub fn write_response(
    stream: &mut TcpStream,
    status: &str,
    ctype: &str,
    body: &[u8],
    keep_alive: bool,
    cache_control: &str,
) -> std::io::Result<()> {
    let conn = if keep_alive { "keep-alive" } else { "close" };
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nCache-Control: {cache_control}\r\nConnection: {conn}\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

// Write one complete JSON HTTP/1.1 response.
pub fn write_json(
    stream: &mut TcpStream,
    status: &str,
    value: &Value,
    keep_alive: bool,
    cache_control: &str,
) -> std::io::Result<()> {
    let body = serde_json::to_vec(value).unwrap_or_default();
    write_response(
        stream,
        status,
        "application/json; charset=utf-8",
        &body,
        keep_alive,
        cache_control,
    )
}

// Start a Server-Sent Events stream with standard headers.
pub fn begin_sse(stream: &mut TcpStream, keep_alive: bool) -> std::io::Result<()> {
    let conn = if keep_alive { "keep-alive" } else { "close" };
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream; charset=utf-8\r\nCache-Control: no-store\r\nConnection: {conn}\r\n\r\n"
    );
    stream.write_all(head.as_bytes())?;
    stream.flush()
}

// Write one `data:` SSE frame and flush.
pub fn write_sse_data(stream: &mut TcpStream, payload: &str) -> std::io::Result<()> {
    stream.write_all(format!("data: {payload}\n\n").as_bytes())?;
    stream.flush()
}

// Write a keep-alive comment ping on an open SSE stream.
pub fn write_sse_ping(stream: &mut TcpStream) -> std::io::Result<()> {
    stream.write_all(b": ping\n\n")?;
    stream.flush()
}
