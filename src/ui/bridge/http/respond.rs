// Bridge HTTP response wrappers and the door's standard error shape.

use std::net::TcpStream;

use serde_json::Value;

use crate::ipc::contract::Frame;
use crate::platform::http::server;

// One whole answer: sent with connection keep-alive or close depending on client request.
pub fn respond(
    stream: &mut TcpStream,
    status: &str,
    ctype: &str,
    body: &[u8],
    keep_alive: bool,
) -> std::io::Result<()> {
    server::write_response(stream, status, ctype, body, keep_alive, "no-cache")
}

pub fn respond_json(
    stream: &mut TcpStream,
    status: &str,
    value: &Value,
    keep_alive: bool,
) -> std::io::Result<()> {
    server::write_json(stream, status, value, keep_alive, "no-cache")
}

// Start a Server-Sent Events stream for bridge subscriptions.
pub fn begin_stream(stream: &mut TcpStream) -> std::io::Result<()> {
    server::begin_sse(stream, false)
}

pub fn event(stream: &mut TcpStream, frame: &Frame) -> std::io::Result<()> {
    let line = serde_json::to_string(frame).unwrap_or_default();
    server::write_sse_data(stream, &line)
}

// The one error shape the door itself speaks.
pub fn error(code: &str, message: &str) -> Value {
    serde_json::json!({"error": {"code": code, "message": message}})
}
