// HTTP/1.1 request/response types and one reusable keep-alive connection with stale-socket retry and stop hooks.

use std::borrow::Cow;
use std::io::{self, Write};
use std::net::Shutdown;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use anyhow::{Context as _, anyhow, bail};

use super::body::{Body, Shared};
use super::wire::{Target, classify, dial, parse_url, read_head, timed_out, write_request};
use crate::platform::stop::Stop;

#[derive(Clone, Copy)]
pub enum Method {
    Get,
    Put,
    Post,
}

impl Method {
    pub(super) fn text(self) -> &'static str {
        match self {
            Method::Get => "GET",
            Method::Put => "PUT",
            Method::Post => "POST",
        }
    }
}

pub enum RequestBody<'a> {
    Bytes(Cow<'a, [u8]>),
    Stream {
        len: usize,
        write: &'a dyn Fn(&mut dyn Write) -> anyhow::Result<()>,
    },
}

impl<'a> RequestBody<'a> {
    pub(super) fn len(&self) -> usize {
        match self {
            RequestBody::Bytes(bytes) => bytes.len(),
            RequestBody::Stream { len, .. } => *len,
        }
    }
}

impl<'a> From<&'a [u8]> for RequestBody<'a> {
    fn from(bytes: &'a [u8]) -> Self {
        RequestBody::Bytes(Cow::Borrowed(bytes))
    }
}

impl From<Vec<u8>> for RequestBody<'_> {
    fn from(bytes: Vec<u8>) -> Self {
        RequestBody::Bytes(Cow::Owned(bytes))
    }
}

impl<'a> From<Cow<'a, [u8]>> for RequestBody<'a> {
    fn from(bytes: Cow<'a, [u8]>) -> Self {
        RequestBody::Bytes(bytes)
    }
}

// Count the exact wire byte length of a streamed body without allocating a buffer.
pub fn measure_body(
    write: impl FnOnce(&mut dyn Write) -> anyhow::Result<()>,
) -> anyhow::Result<usize> {
    struct CountingWriter(usize);
    impl Write for CountingWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.0 += buf.len();
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }
    let mut counter = CountingWriter(0);
    write(&mut counter)?;
    Ok(counter.0)
}

pub struct Request<'a> {
    pub method: Method,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: RequestBody<'a>,
}

impl<'a> Request<'a> {
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            method: Method::Get,
            url: url.into(),
            headers: Vec::new(),
            body: RequestBody::Bytes(Cow::Borrowed(&[])),
        }
    }

    pub fn post(url: impl Into<String>, body: &'a [u8]) -> Self {
        Self {
            method: Method::Post,
            url: url.into(),
            headers: Vec::new(),
            body: RequestBody::Bytes(Cow::Borrowed(body)),
        }
    }
}

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Body,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    pub fn content_length(&self) -> Option<u64> {
        self.header("content-length")
            .and_then(|v| v.trim().parse::<u64>().ok())
    }

    pub fn content_type(&self) -> Option<&str> {
        self.header("content-type")
    }
}

// One connection kept alive across calls: reused while the host and scheme stay the same and the last exchange left it clean.
pub struct Connector {
    shared: Option<Arc<Shared>>,
    key: Option<Key>,
}

#[derive(Clone, PartialEq, Eq)]
struct Key {
    tls: bool,
    host: String,
    port: u16,
}

impl Default for Connector {
    fn default() -> Self {
        Self::new()
    }
}

impl Connector {
    pub fn new() -> Self {
        Self {
            shared: None,
            key: None,
        }
    }

    // Drop the current connection; the next exchange dials fresh.
    pub fn reset(&mut self) {
        if let Some(shared) = &self.shared {
            shared.alive.store(false, Ordering::Release);
        }
        self.shared = None;
    }

    pub fn exchange(
        &mut self,
        req: &Request<'_>,
        stop: Option<&Arc<Stop>>,
        keep_alive: bool,
        timeout: Option<Duration>,
    ) -> anyhow::Result<Response> {
        let target = parse_url(&req.url)?;
        let key = Key {
            tls: target.tls,
            host: target.host.clone(),
            port: target.port,
        };
        let mut attempt = 0u8;
        loop {
            let reused = self.shared.as_ref().is_some_and(|shared| {
                self.key.as_ref() == Some(&key) && shared.alive.load(Ordering::Acquire)
            });
            if !reused {
                self.shared = None;
                self.key = Some(key.clone());
                let conn =
                    dial(&target, timeout).with_context(|| format!("connecting {}", req.url))?;
                self.shared = Some(Arc::new(Shared {
                    conn: Mutex::new(Some(conn)),
                    alive: AtomicBool::new(true),
                }));
            }
            match self.try_exchange(&target, req, stop, keep_alive, timeout) {
                Ok(response) => return Ok(response),
                Err(e) => {
                    if let Some(shared) = &self.shared {
                        shared.alive.store(false, Ordering::Release);
                    }
                    // A stale keep-alive socket fails at the head, and one fresh dial settles it; a read timeout does not, since dialing again would resend a request the host may already hold.
                    if reused && attempt == 0 && !timed_out(&e) {
                        attempt += 1;
                        continue;
                    }
                    return Err(e);
                }
            }
        }
    }

    fn try_exchange(
        &self,
        target: &Target,
        req: &Request<'_>,
        stop: Option<&Arc<Stop>>,
        keep_alive: bool,
        timeout: Option<Duration>,
    ) -> anyhow::Result<Response> {
        let shared = self
            .shared
            .clone()
            .ok_or_else(|| anyhow!("no connection"))?;
        let raw = {
            let guard = shared
                .conn
                .lock()
                .map_err(|_| anyhow!("connection lock poisoned"))?;
            guard
                .as_ref()
                .ok_or_else(|| anyhow!("connection gone"))?
                .raw()?
        };
        let _ = raw.set_read_timeout(timeout);
        let hook = match stop {
            Some(signal) => {
                if signal.is_stopped() {
                    bail!("cancelled");
                }
                Some(signal.on_stop(move || {
                    let _ = raw.shutdown(Shutdown::Both);
                }))
            }
            None => None,
        };
        let (status, headers) = {
            let mut guard = shared
                .conn
                .lock()
                .map_err(|_| anyhow!("connection lock poisoned"))?;
            let conn = guard.as_mut().ok_or_else(|| anyhow!("connection gone"))?;
            write_request(conn, req, target, keep_alive)?;
            read_head(conn)?
        };
        let (mode, reusable) = classify(&headers, status, keep_alive);
        Ok(Response {
            status,
            headers,
            body: Body::new(shared, mode, hook, reusable),
        })
    }
}

// A one-shot request on its own connection; the body keeps the socket open until it is read or dropped.
pub fn fetch(req: Request<'_>, timeout: Option<Duration>) -> anyhow::Result<Response> {
    let mut connector = Connector::new();
    connector.exchange(&req, None, false, timeout)
}
