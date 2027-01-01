// One connection answered: its file, one frame and its answer, or one conversation's stream.

use std::io::{BufReader, Read};
use std::net::TcpStream;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

use crate::ui::session::Frame;

use super::host;
use super::local;
use super::respond;
use super::route;
use super::rpc;
use super::ws;
use crate::platform::http::server::{self, ServerRequest};
use crate::ui::bridge::adapter::events;
use crate::ui::bridge::adapter::manifest::Adapter;
use crate::ui::bridge::manager::Hub;
use crate::ui::bridge::run::Options;

// A body larger than this is not a question anybody asks of a local bridge.
const MAX_BODY: usize = 8 * 1024 * 1024;

// Closes a tab's last socket when this connection ends, whatever path the request leaves by, so the tab's connections go with it.
pub(super) struct TabClose<'a> {
    pub hub: &'a Hub,
    pub tab: String,
}

impl Drop for TabClose<'_> {
    fn drop(&mut self) {
        self.hub.close_socket(&self.tab);
    }
}

pub fn serve(stream: TcpStream, options: &Options, hub: &Hub) -> std::io::Result<()> {
    let peer = stream.peer_addr()?;
    stream.set_read_timeout(Some(Duration::from_secs(15)))?;
    let mut reader = BufReader::new(stream);

    let first = match server::read_request(&mut reader, MAX_BODY) {
        Ok(request) => request,
        Err(e) => {
            if matches!(
                e.kind(),
                std::io::ErrorKind::UnexpectedEof
                    | std::io::ErrorKind::TimedOut
                    | std::io::ErrorKind::WouldBlock
            ) {
                return Ok(());
            }
            let answer = respond::error("bad_request", &e.to_string());
            return respond::respond_json(reader.get_mut(), "400 Bad Request", &answer, false);
        }
    };
    reader.get_ref().set_read_timeout(None)?;

    let tab = first.query_param("tab").unwrap_or_default().to_string();
    hub.open_socket(&tab);
    let _close = TabClose { hub, tab };

    if first.is_websocket() {
        let part = reader.buffer().to_vec();
        let raw = reader.into_inner();
        return ws::serve_ws(raw, peer, &first, part, options, hub);
    }

    let mut request = first;
    loop {
        let keep_alive = request.keep_alive();
        let is_stream = handle_request(reader.get_mut(), peer, &request, options, hub, keep_alive)?;
        if is_stream || !keep_alive {
            break;
        }

        // Keep-alive idle timeout waiting for subsequent requests from the same client.
        reader
            .get_ref()
            .set_read_timeout(Some(Duration::from_secs(15)))?;
        request = match server::read_request(&mut reader, MAX_BODY) {
            Ok(req) => req,
            Err(_) => break,
        };
        reader.get_ref().set_read_timeout(None)?;
    }
    Ok(())
}

// Answer one request on the wire; returns true when the connection transitioned into a stream.
fn handle_request(
    stream: &mut TcpStream,
    peer: std::net::SocketAddr,
    request: &ServerRequest,
    options: &Options,
    hub: &Hub,
    keep_alive: bool,
) -> std::io::Result<bool> {
    if request.method == "GET" {
        let name = request.path.trim_start_matches('/');
        match options.webui.file(name) {
            Some((kind, body)) => respond::respond(stream, "200 OK", kind, &body, keep_alive)?,
            None => respond::respond_json(
                stream,
                "404 Not Found",
                &respond::error("no_route", "no file of that name in the webui directory"),
                keep_alive,
            )?,
        };
        return Ok(false);
    }
    if request.method != "POST" {
        respond::respond_json(
            stream,
            "405 Method Not Allowed",
            &respond::error(
                "no_route",
                "the bridge takes GET for a file and POST for a frame",
            ),
            false,
        )?;
        return Ok(false);
    }
    let Some(named) = request.head(route::HEADER) else {
        let answer = respond::error(
            "unknown_adapter",
            "no X-Bridge-Adapter head names this request",
        );
        respond::respond_json(stream, "403 Forbidden", &answer, false)?;
        return Ok(false);
    };
    let Some(adapter) = options.manifest.adapter(named) else {
        let answer = respond::error("unknown_adapter", "no adapter of that name in adapters.yml");
        respond::respond_json(stream, "403 Forbidden", &answer, false)?;
        return Ok(false);
    };
    if let Err(why) = route::admitted(adapter, peer) {
        let answer = respond::error("remote_refused", why);
        respond::respond_json(stream, "403 Forbidden", &answer, false)?;
        return Ok(false);
    }
    let body: serde_json::Value = match serde_json::from_slice(&request.body) {
        Ok(body) => body,
        Err(e) => {
            let answer = respond::error("bad_request", &e.to_string());
            respond::respond_json(stream, "400 Bad Request", &answer, false)?;
            return Ok(false);
        }
    };
    let frame = match rpc::frame_of(adapter, &body) {
        Ok(frame) => frame,
        Err((status, answer)) => {
            respond::respond_json(stream, &status_line(status), &answer, keep_alive)?;
            return Ok(false);
        }
    };
    let tab = request.query_param("tab").unwrap_or_default();
    if rpc::is_watch(&frame) {
        follow(stream, adapter, hub, tab, &frame)?;
        return Ok(true);
    }
    if frame.kind == "subscribe" && frame.name == "watch" {
        let answer = respond::error(
            "bad_request",
            "a frame that follows a conversation names `session`; close the connection to stop",
        );
        respond::respond_json(stream, "400 Bad Request", &answer, keep_alive)?;
        return Ok(false);
    }
    let (status, answer) = dispatch_frame(hub, tab, frame);
    respond::respond_json(stream, &status_line(status), &answer, keep_alive)?;
    Ok(false)
}

// Dispatch one non-watch bridge frame (`host`, `local`, or upstream IPC) and return `(http_status, json_body)`.
pub(super) fn dispatch_frame(hub: &Hub, tab: &str, frame: Frame) -> (u16, serde_json::Value) {
    if frame.kind == "host" {
        return match host::apply(hub, &frame) {
            Ok(answer) => (200, answer),
            Err((status, answer)) => (status, answer),
        };
    }
    if frame.kind == "local" {
        return match local::answer(&frame) {
            Some(answer) => (200, answer),
            None => (
                400,
                respond::error(
                    "bad_request",
                    "the door answers local frames: `list`, `title` and `git`",
                ),
            ),
        };
    }
    let held = match rpc::session_of(&frame) {
        Some(session) => hub.get(tab, session),
        None => hub.bare(),
    };
    let held = match held {
        Ok(held) => held,
        Err(e) => return (502, respond::error("upstream_closed", &e)),
    };
    match rpc::ask(&held, frame) {
        Ok(answer) => (200, rpc::answer(&answer)),
        Err(e) => (504, respond::error("upstream_silent", &e)),
    }
}

fn follow(
    stream: &mut TcpStream,
    adapter: &Adapter,
    hub: &Hub,
    tab: &str,
    frame: &Frame,
) -> std::io::Result<()> {
    let Some(session) = rpc::session_of(frame) else {
        let answer = respond::error(
            "bad_request",
            "a frame that follows a conversation names `session`",
        );
        return respond::respond_json(stream, "400 Bad Request", &answer, false);
    };
    let held = match hub.watch(tab, session) {
        Ok(held) => held,
        Err(e) => {
            let answer = respond::error("upstream_closed", &e);
            return respond::respond_json(stream, "502 Bad Gateway", &answer, false);
        }
    };
    let (tx, frames) = mpsc::channel();
    respond::begin_stream(stream)?;
    let Some(id) = held.listen(tx) else {
        return Ok(());
    };
    {
        let held = Arc::clone(&held);
        let mut watch = stream.try_clone()?;
        std::thread::Builder::new()
            .name(format!("bridge-follow-{id}"))
            .spawn(move || {
                let mut sink = [0u8; 64];
                while matches!(watch.read(&mut sink), Ok(n) if n > 0) {}
                held.unlisten(id);
            })
            .map_err(std::io::Error::other)?;
    }
    for frame in frames {
        for piece in events::take(adapter, frame) {
            if respond::event(stream, &piece).is_err() {
                return Ok(());
            }
        }
    }
    Ok(())
}

fn status_line(status: u16) -> String {
    match status {
        200 => "200 OK",
        400 => "400 Bad Request",
        403 => "403 Forbidden",
        404 => "404 Not Found",
        502 => "502 Bad Gateway",
        504 => "504 Gateway Timeout",
        _ => "500 Internal Server Error",
    }
    .to_string()
}
