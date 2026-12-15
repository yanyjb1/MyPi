// Scripted local OpenAI-compatible mock HTTP/SSE gateway for end-to-end tests.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::Result;
use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub enum MockReply {
    Text {
        thinking: Option<String>,
        content: String,
    },
    ToolCall {
        thinking: Option<String>,
        call_id: String,
        name: String,
        args: Value,
    },
    SlowText {
        chunks: Vec<String>,
        delay_ms: u64,
    },
    HttpError {
        status: u16,
        body: String,
    },
}

#[derive(Debug, Clone)]
pub struct RecordedRequest {
    pub model: String,
    pub messages_len: usize,
    pub raw_body: String,
}

pub struct MockGateway {
    pub url: String,
    queue: Arc<Mutex<VecDeque<MockReply>>>,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
    stop: Arc<AtomicBool>,
}

impl MockGateway {
    pub fn start() -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let port = listener.local_addr()?.port();
        let queue = Arc::new(Mutex::new(VecDeque::new()));
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let q = Arc::clone(&queue);
        let r = Arc::clone(&requests);
        let s = Arc::clone(&stop);
        std::thread::Builder::new()
            .name("it-mock-gw".to_string())
            .spawn(move || {
                while !s.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((stream, _)) => {
                            let q = Arc::clone(&q);
                            let r = Arc::clone(&r);
                            let _ = std::thread::spawn(move || handle_http(stream, q, r));
                        }
                        Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            })?;
        Ok(Self {
            url: format!("http://127.0.0.1:{port}/v1"),
            queue,
            requests,
            stop,
        })
    }

    pub fn push(&self, reply: MockReply) {
        self.queue.lock().unwrap().push_back(reply);
    }

    pub fn requests(&self) -> Vec<RecordedRequest> {
        self.requests.lock().unwrap().clone()
    }
}

impl Drop for MockGateway {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn handle_http(
    mut stream: TcpStream,
    queue: Arc<Mutex<VecDeque<MockReply>>>,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
) {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let body = match read_http_body(&mut stream) {
        Ok(b) => b,
        Err(_) => return,
    };
    let parsed: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
    let model = parsed
        .get("model")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let messages_len = parsed
        .get("messages")
        .and_then(|v| v.as_array())
        .map(|a| a.len())
        .unwrap_or(0);
    requests.lock().unwrap().push(RecordedRequest {
        model: model.clone(),
        messages_len,
        raw_body: body,
    });

    let reply = queue
        .lock()
        .unwrap()
        .pop_front()
        .unwrap_or(MockReply::Text {
            thinking: None,
            content: "default-ok".to_string(),
        });

    match reply {
        MockReply::HttpError { status, body } => {
            let resp = format!(
                "HTTP/1.1 {status} Error\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = stream.write_all(resp.as_bytes());
            let _ = stream.flush();
        }
        MockReply::Text { thinking, content } => {
            if write_sse_head(&mut stream).is_err() {
                return;
            }
            if let Some(t) = thinking {
                let _ = write_sse_chunk(&mut stream, &model, json!({"reasoning_content": t}), None);
            }
            let _ = write_sse_chunk(&mut stream, &model, json!({"content": content}), None);
            let _ = write_sse_done(&mut stream, &model, "stop");
        }
        MockReply::ToolCall {
            thinking,
            call_id,
            name,
            args,
        } => {
            if write_sse_head(&mut stream).is_err() {
                return;
            }
            if let Some(t) = thinking {
                let _ = write_sse_chunk(&mut stream, &model, json!({"reasoning_content": t}), None);
            }
            let args_str = serde_json::to_string(&args).unwrap_or_else(|_| "{}".to_string());
            let delta = json!({
                "tool_calls": [{
                    "index": 0,
                    "id": call_id,
                    "type": "function",
                    "function": { "name": name, "arguments": args_str }
                }]
            });
            let _ = write_sse_chunk(&mut stream, &model, delta, None);
            let _ = write_sse_done(&mut stream, &model, "tool_calls");
        }
        MockReply::SlowText { chunks, delay_ms } => {
            if write_sse_head(&mut stream).is_err() {
                return;
            }
            for chunk in chunks {
                if write_sse_chunk(&mut stream, &model, json!({"content": chunk}), None).is_err() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(delay_ms));
            }
            let _ = write_sse_done(&mut stream, &model, "stop");
        }
    }
}

fn read_http_body(stream: &mut TcpStream) -> Result<String> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut content_len = 0usize;
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader.read_line(&mut line)?;
        if n == 0 || line == "\r\n" || line == "\n" {
            break;
        }
        if let Some((k, v)) = line.split_once(':')
            && k.trim().eq_ignore_ascii_case("content-length")
        {
            content_len = v.trim().parse().unwrap_or(0);
        }
    }
    let mut buf = vec![0u8; content_len];
    if content_len > 0 {
        reader.read_exact(&mut buf)?;
    }
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

fn write_sse_head(stream: &mut TcpStream) -> Result<()> {
    stream.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
    )?;
    stream.flush()?;
    Ok(())
}

fn write_sse_chunk(
    stream: &mut TcpStream,
    model: &str,
    delta: Value,
    finish: Option<&str>,
) -> Result<()> {
    let payload = json!({
        "id": "chatcmpl-it",
        "object": "chat.completion.chunk",
        "model": model,
        "choices": [{ "index": 0, "delta": delta, "finish_reason": finish }]
    });
    writeln!(stream, "data: {payload}\n")?;
    stream.flush()?;
    Ok(())
}

fn write_sse_done(stream: &mut TcpStream, model: &str, reason: &str) -> Result<()> {
    write_sse_chunk(stream, model, json!({}), Some(reason))?;
    let usage = json!({
        "id": "chatcmpl-it",
        "object": "chat.completion.chunk",
        "model": model,
        "choices": [],
        "usage": {
            "prompt_tokens": 1200,
            "completion_tokens": 300,
            "total_tokens": 1500,
            "prompt_tokens_details": { "cached_tokens": 200 }
        }
    });
    writeln!(stream, "data: {usage}\n")?;
    writeln!(stream, "data: [DONE]\n")?;
    stream.flush()?;
    Ok(())
}
