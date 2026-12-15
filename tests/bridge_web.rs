// End-to-end behavioral tests for the HTTP bridge and WebUI adapter contract.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use common::{MockReply, TestEnv};
use serde_json::{Value, json};

fn http_get(port: u16, path: &str) -> (String, String) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let req = format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n");
    stream.write_all(req.as_bytes()).unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let status = head.lines().next().unwrap_or("").to_string();
    (status, body.to_string())
}

fn http_post_frame(port: u16, adapter: &str, frame: Value) -> (String, Value) {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let body = serde_json::to_string(&frame).unwrap();
    let req = format!(
        "POST / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Bridge-Adapter: {adapter}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    stream.write_all(req.as_bytes()).unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    let (head, resp_body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, "{}"));
    let status = head.lines().next().unwrap_or("").to_string();
    let parsed: Value = serde_json::from_str(resp_body.trim()).unwrap_or(Value::Null);
    (status, parsed)
}

#[test]
fn bridge_serves_webui_and_session_branch_api() {
    let mut env = TestEnv::start("bridge-api").unwrap();
    let port = env.start_bridge().unwrap();

    // 1. GET / serves the WebUI HTML page.
    let (status, html) = http_get(port, "/");
    assert!(status.contains("200"), "GET / failed: {status}");
    assert!(
        html.contains("<html") || html.contains("<!DOCTYPE html"),
        "unexpected HTML: {html}"
    );

    // 2. Unknown adapter must be rejected with 403.
    let (bad_status, _) = http_post_frame(
        port,
        "intruder",
        json!({ "kind": "call", "name": "sessions", "payload": {} }),
    );
    assert!(
        bad_status.contains("403"),
        "expected 403 for unknown adapter, got {bad_status}"
    );

    // 3. Create a session via bridge POST and query it back via call/init and call/sessions.
    let (st_init, created) = http_post_frame(
        port,
        "web",
        json!({
            "kind": "post",
            "name": "init",
            "payload": { "cwd": env.work_dir.to_string_lossy() }
        }),
    );
    assert!(
        st_init.contains("200"),
        "post/init failed: {st_init} {created}"
    );
    let sid = created["session"].as_i64().unwrap();

    let (st_call, init_data) = http_post_frame(
        port,
        "web",
        json!({ "kind": "call", "name": "init", "payload": { "session": sid } }),
    );
    assert!(st_call.contains("200"), "call/init failed: {st_call}");
    assert!(
        init_data["branches"].is_array(),
        "call/init missing branches: {init_data}"
    );

    let (st_list, list_data) = http_post_frame(
        port,
        "web",
        json!({ "kind": "call", "name": "sessions", "payload": {} }),
    );
    assert!(st_list.contains("200"), "call/sessions failed: {st_list}");
    assert!(
        list_data["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"].as_i64() == Some(sid)),
        "new session missing from bridge sessions list: {list_data}"
    );
}

#[test]
fn bridge_completes_streaming_turn_and_persists_history() {
    let mut env = TestEnv::start("bridge-turn").unwrap();
    env.gateway.push(MockReply::Text {
        thinking: Some("bridge thinking".to_string()),
        content: "hello via http bridge".to_string(),
    });
    let port = env.start_bridge().unwrap();

    let (_, created) = http_post_frame(
        port,
        "web",
        json!({
            "kind": "post",
            "name": "init",
            "payload": { "cwd": env.work_dir.to_string_lossy() }
        }),
    );
    let sid = created["session"].as_i64().unwrap();

    // Open an SSE watch stream on a background thread so the session stays alive and receives live chunks.
    let mut watch_stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    watch_stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let watch_body = serde_json::to_string(&json!({
        "kind": "subscribe",
        "name": "watch",
        "payload": { "session": sid }
    }))
    .unwrap();
    let watch_req = format!(
        "POST / HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nX-Bridge-Adapter: web\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{watch_body}",
        watch_body.len()
    );
    watch_stream.write_all(watch_req.as_bytes()).unwrap();
    let mut reader = BufReader::new(watch_stream);
    // Read HTTP response headers for the SSE stream before submitting.
    let mut hdr = String::new();
    loop {
        hdr.clear();
        let n = reader.read_line(&mut hdr).unwrap();
        if n == 0 || hdr == "\r\n" || hdr == "\n" {
            break;
        }
    }

    // Submit a turn via HTTP POST.
    let (st_sub, sub_resp) = http_post_frame(
        port,
        "web",
        json!({
            "kind": "subscribe",
            "name": "submit",
            "payload": { "session": sid, "text": "ping from webui" }
        }),
    );
    assert!(
        st_sub.contains("200"),
        "bridge submit failed: {st_sub} {sub_resp}"
    );

    // Read SSE lines until the closing structure receipt arrives.
    let mut saw_text = false;
    let mut saw_closed = false;
    let mut line = String::new();
    for _ in 0..200 {
        line.clear();
        if reader.read_line(&mut line).unwrap_or(0) == 0 {
            break;
        }
        if let Some(json_str) = line.strip_prefix("data:") {
            let trimmed = json_str.trim();
            if trimmed.contains("hello via http bridge") {
                saw_text = true;
            }
            if let Ok(v) = serde_json::from_str::<Value>(trimmed)
                && v["payload"].get("ranges").is_some()
                && v["payload"].get("closed").and_then(|c| c.as_bool()) != Some(false)
            {
                saw_closed = true;
                break;
            }
        }
    }
    assert!(saw_text, "SSE stream did not deliver assistant text");
    assert!(
        saw_closed,
        "SSE stream did not deliver closing turn receipt"
    );

    // Verify the turn is persisted and readable via call/init.
    let (_, init_after) = http_post_frame(
        port,
        "web",
        json!({ "kind": "call", "name": "init", "payload": { "session": sid } }),
    );
    assert!(
        init_after["blocks"]
            .to_string()
            .contains("hello via http bridge"),
        "persisted blocks missing reply: {init_after}"
    );
}
