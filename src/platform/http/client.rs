// The hand-written HTTP/1.1 client: TLS, chunked bodies, one reusable connection, and a stop that cuts a blocked read.

use std::borrow::Cow;
use std::io::{self, BufWriter, Read, Write};
use std::net::{Shutdown, TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use anyhow::{Context as _, anyhow, bail};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

use crate::platform::stop::{Hook, Stop};

// How long a connect attempt may take before the host is called unreachable.
const CONNECT: Duration = Duration::from_secs(30);
// A guard against a host that never closes a head or a chunk-size line.
const LINE_LIMIT: usize = 64 * 1024;
// Match one full TLS record (16 KiB) when streaming a request body onto the wire.
const STREAM_BUF: usize = 16 * 1024;

#[derive(Clone, Copy)]
pub enum Method {
    Get,
    Put,
    Post,
}

impl Method {
    fn text(self) -> &'static str {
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
    fn len(&self) -> usize {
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

// The response body as a Reader: length, chunked, or up to close. Draining it to the end leaves the connection reusable.
pub struct Body {
    shared: Arc<Shared>,
    mode: Mode,
    // Held for as long as the body: dropping it unregisters the interrupt that shuts the socket.
    _hook: Option<Hook>,
    done: bool,
    reusable: bool,
}

enum Mode {
    Empty,
    Length(u64),
    Chunked { left: u64, finished: bool },
    Close,
}

struct Shared {
    conn: Mutex<Option<Conn>>,
    alive: AtomicBool,
}

enum Conn {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Conn {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(stream) => stream.read(buf),
            Conn::Tls(stream) => stream.read(buf),
        }
    }

    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(stream) => stream.write(buf),
            Conn::Tls(stream) => stream.write(buf),
        }
    }

    fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        match self {
            Conn::Plain(stream) => stream.write_all(buf),
            Conn::Tls(stream) => stream.write_all(buf),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Conn::Plain(stream) => stream.flush(),
            Conn::Tls(stream) => stream.flush(),
        }
    }

    // A clone of the socket under the TLS layer, so a stop can cut a read already blocked on it.
    fn raw(&self) -> io::Result<TcpStream> {
        match self {
            Conn::Plain(stream) => stream.try_clone(),
            Conn::Tls(stream) => stream.get_ref().try_clone(),
        }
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
            body: Body {
                shared,
                mode,
                _hook: hook,
                done: false,
                reusable,
            },
        })
    }
}

// A one-shot request on its own connection; the body keeps the socket open until it is read or dropped.
pub fn fetch(req: Request<'_>, timeout: Option<Duration>) -> anyhow::Result<Response> {
    let mut connector = Connector::new();
    connector.exchange(&req, None, false, timeout)
}

impl Body {
    // The body may sit silent far longer than the head may: swap the socket's read deadline once the head is in.
    pub fn set_read_timeout(&self, limit: Duration) {
        if let Ok(guard) = self.shared.conn.lock()
            && let Some(conn) = guard.as_ref()
            && let Ok(raw) = conn.raw()
        {
            let _ = raw.set_read_timeout(Some(limit));
        }
    }

    // Read up to `limit` bytes; returns `(bytes, truncated)` without buffering an unbounded body.
    pub fn read_capped(&mut self, limit: usize) -> io::Result<(Vec<u8>, bool)> {
        let mut out = Vec::new();
        let mut buf = [0u8; 8192];
        loop {
            let n = self.read(&mut buf)?;
            if n == 0 {
                return Ok((out, false));
            }
            let room = limit.saturating_sub(out.len());
            if n <= room {
                out.extend_from_slice(&buf[..n]);
            } else {
                out.extend_from_slice(&buf[..room]);
                return Ok((out, true));
            }
        }
    }
}

impl Read for Body {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let Body {
            shared,
            mode,
            done,
            reusable,
            ..
        } = self;
        if *done {
            return Ok(0);
        }
        let mut guard = shared
            .conn
            .lock()
            .map_err(|_| io::Error::other("connection lock poisoned"))?;
        let Some(conn) = guard.as_mut() else {
            *done = true;
            return Ok(0);
        };
        match mode {
            Mode::Empty => {
                *done = true;
                shared.alive.store(*reusable, Ordering::Release);
                Ok(0)
            }
            Mode::Length(left) => {
                if *left == 0 {
                    *done = true;
                    shared.alive.store(*reusable, Ordering::Release);
                    return Ok(0);
                }
                let want = buf.len().min(*left as usize);
                match conn.read(&mut buf[..want]) {
                    Ok(0) => {
                        *done = true;
                        shared.alive.store(false, Ordering::Release);
                        Ok(0)
                    }
                    Ok(n) => {
                        *left -= n as u64;
                        if *left == 0 {
                            *done = true;
                            shared.alive.store(*reusable, Ordering::Release);
                        }
                        Ok(n)
                    }
                    Err(e) => {
                        *done = true;
                        shared.alive.store(false, Ordering::Release);
                        Err(e)
                    }
                }
            }
            Mode::Close => match conn.read(buf) {
                Ok(0) => {
                    *done = true;
                    shared.alive.store(false, Ordering::Release);
                    Ok(0)
                }
                Ok(n) => Ok(n),
                Err(e) => {
                    *done = true;
                    shared.alive.store(false, Ordering::Release);
                    Err(e)
                }
            },
            Mode::Chunked { left, finished } => {
                if *finished {
                    *done = true;
                    shared.alive.store(*reusable, Ordering::Release);
                    return Ok(0);
                }
                if *left == 0 {
                    let line = read_line(conn)?;
                    let size = parse_chunk_size(&line)?;
                    if size == 0 {
                        loop {
                            if read_line(conn)?.is_empty() {
                                break;
                            }
                        }
                        *finished = true;
                        *done = true;
                        shared.alive.store(*reusable, Ordering::Release);
                        return Ok(0);
                    }
                    *left = size;
                }
                let want = buf.len().min(*left as usize);
                let n = match conn.read(&mut buf[..want]) {
                    Ok(0) => {
                        *done = true;
                        shared.alive.store(false, Ordering::Release);
                        return Err(io::Error::new(
                            io::ErrorKind::UnexpectedEof,
                            "chunk stream closed",
                        ));
                    }
                    Ok(n) => n,
                    Err(e) => {
                        *done = true;
                        shared.alive.store(false, Ordering::Release);
                        return Err(e);
                    }
                };
                *left -= n as u64;
                if *left == 0 {
                    let _ = read_line(conn)?;
                }
                Ok(n)
            }
        }
    }
}

// A body left half-read (a cancelled stream) is drained here, so a reusable connection starts the next request clean.
impl Drop for Body {
    fn drop(&mut self) {
        if self.done {
            return;
        }
        if !self.reusable {
            // This connection cannot serve another request: say so now, so no later exchange reads these leftover bytes as its own head.
            self.shared.alive.store(false, Ordering::Release);
            return;
        }
        let mut scratch = [0u8; 8192];
        loop {
            match self.read(&mut scratch) {
                Ok(0) => break,
                Ok(_) => continue,
                Err(_) => {
                    self.shared.alive.store(false, Ordering::Release);
                    break;
                }
            }
        }
    }
}

struct Target {
    tls: bool,
    host: String,
    port: u16,
    path: String,
}

fn parse_url(url: &str) -> anyhow::Result<Target> {
    let (scheme, rest) = url
        .split_once("://")
        .ok_or_else(|| anyhow!("no scheme in `{url}`"))?;
    let tls = match scheme.to_ascii_lowercase().as_str() {
        "https" => true,
        "http" => false,
        other => bail!("unsupported scheme `{other}`"),
    };
    let (authority, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let default_port = if tls { 443 } else { 80 };
    let (host, port) = split_authority(authority, default_port)?;
    if host.is_empty() {
        bail!("no host in `{url}`");
    }
    Ok(Target {
        tls,
        host,
        port,
        path: path.to_string(),
    })
}

fn split_authority(authority: &str, default_port: u16) -> anyhow::Result<(String, u16)> {
    if let Some(rest) = authority.strip_prefix('[') {
        // [ipv6] or [ipv6]:port
        let (inner, tail) = rest
            .split_once(']')
            .ok_or_else(|| anyhow!("bad ipv6 authority `{authority}`"))?;
        let port = match tail.strip_prefix(':') {
            Some(p) => p
                .parse::<u16>()
                .with_context(|| format!("bad port in `{authority}`"))?,
            None => default_port,
        };
        return Ok((inner.to_string(), port));
    }
    match authority.rsplit_once(':') {
        Some((host, port)) => Ok((
            host.to_string(),
            port.parse::<u16>()
                .with_context(|| format!("bad port in `{authority}`"))?,
        )),
        None => Ok((authority.to_string(), default_port)),
    }
}

fn dial(target: &Target, timeout: Option<Duration>) -> anyhow::Result<Conn> {
    let addrs = (target.host.as_str(), target.port)
        .to_socket_addrs()
        .with_context(|| format!("resolving {}:{}", target.host, target.port))?;
    let mut last = None;
    let mut socket = None;
    for addr in addrs {
        match TcpStream::connect_timeout(&addr, CONNECT) {
            Ok(stream) => {
                socket = Some(stream);
                break;
            }
            Err(e) => last = Some(e),
        }
    }
    let socket = socket
        .ok_or_else(|| anyhow!("cannot reach {}:{}: {:?}", target.host, target.port, last))?;
    let _ = socket.set_nodelay(true);
    if let Some(limit) = timeout {
        let _ = socket.set_read_timeout(Some(limit));
        let _ = socket.set_write_timeout(Some(limit));
    }
    if !target.tls {
        return Ok(Conn::Plain(socket));
    }
    let name = ServerName::try_from(target.host.clone())
        .map_err(|_| anyhow!("`{}` is not a valid tls name", target.host))?;
    let session = ClientConnection::new(tls_config(), name)?;
    Ok(Conn::Tls(Box::new(StreamOwned::new(session, socket))))
}

fn tls_config() -> Arc<ClientConfig> {
    static CONFIG: LazyLock<Arc<ClientConfig>> = LazyLock::new(|| {
        let mut roots = RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let config = ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("the ring provider offers the default versions")
            .with_root_certificates(roots)
            .with_no_client_auth();
        Arc::new(config)
    });
    CONFIG.clone()
}

fn write_request(
    conn: &mut Conn,
    req: &Request<'_>,
    target: &Target,
    keep_alive: bool,
) -> anyhow::Result<()> {
    let mut head = String::new();
    head.push_str(req.method.text());
    head.push(' ');
    head.push_str(&target.path);
    head.push_str(" HTTP/1.1\r\n");
    head.push_str("Host: ");
    head.push_str(&host_header(target));
    head.push_str("\r\n");
    for (name, value) in &req.headers {
        if name.eq_ignore_ascii_case("host")
            || name.eq_ignore_ascii_case("content-length")
            || name.eq_ignore_ascii_case("connection")
        {
            continue;
        }
        head.push_str(name);
        head.push_str(": ");
        head.push_str(value);
        head.push_str("\r\n");
    }
    head.push_str(if keep_alive {
        "Connection: keep-alive\r\n"
    } else {
        "Connection: close\r\n"
    });
    head.push_str(&format!("Content-Length: {}\r\n\r\n", req.body.len()));
    conn.write_all(head.as_bytes())?;
    match &req.body {
        RequestBody::Bytes(bytes) => {
            if !bytes.is_empty() {
                conn.write_all(bytes)?;
            }
            conn.flush()?;
        }
        RequestBody::Stream { len, write } => {
            struct ConnWriter<'a> {
                conn: &'a mut Conn,
                written: usize,
            }
            impl Write for ConnWriter<'_> {
                fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                    let n = self.conn.write(buf)?;
                    self.written += n;
                    Ok(n)
                }
                fn flush(&mut self) -> io::Result<()> {
                    self.conn.flush()
                }
            }
            let mut writer = BufWriter::with_capacity(STREAM_BUF, ConnWriter { conn, written: 0 });
            write(&mut writer)?;
            writer.flush()?;
            let inner = writer.into_inner().map_err(|e| e.into_error())?;
            if inner.written != *len {
                bail!(
                    "streamed body length mismatch: declared {len}, wrote {}",
                    inner.written
                );
            }
        }
    }
    Ok(())
}

fn host_header(target: &Target) -> String {
    let default = (target.tls && target.port == 443) || (!target.tls && target.port == 80);
    let host = if target.host.contains(':') {
        format!("[{}]", target.host)
    } else {
        target.host.clone()
    };
    if default {
        host
    } else {
        format!("{host}:{}", target.port)
    }
}

fn read_head(conn: &mut Conn) -> anyhow::Result<(u16, Vec<(String, String)>)> {
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        let n = conn.read(&mut byte)?;
        if n == 0 {
            bail!("connection closed before a response head");
        }
        head.push(byte[0]);
        if head.ends_with(b"\r\n\r\n") {
            break;
        }
        if head.len() > LINE_LIMIT {
            bail!("response head too long");
        }
    }
    let text = String::from_utf8_lossy(&head);
    let mut lines = text.split("\r\n");
    let status = parse_status(lines.next().unwrap_or(""))?;
    let mut headers = Vec::new();
    for line in lines {
        if line.is_empty() {
            break;
        }
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_string(), value.trim().to_string()));
        }
    }
    Ok((status, headers))
}

fn parse_status(line: &str) -> anyhow::Result<u16> {
    let mut parts = line.split_whitespace();
    let _version = parts.next().ok_or_else(|| anyhow!("empty status line"))?;
    let code = parts
        .next()
        .ok_or_else(|| anyhow!("status line has no code: `{line}`"))?;
    code.parse::<u16>()
        .with_context(|| format!("bad status line: `{line}`"))
}

fn classify(headers: &[(String, String)], status: u16, keep_alive: bool) -> (Mode, bool) {
    let find = |name: &str| {
        headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    };
    let chunked = find("transfer-encoding")
        .is_some_and(|value| value.to_ascii_lowercase().contains("chunked"));
    let close = find("connection").is_some_and(|value| value.eq_ignore_ascii_case("close"));
    let length = find("content-length").and_then(|value| value.trim().parse::<u64>().ok());
    let reusable = keep_alive && !close;
    if chunked {
        (
            Mode::Chunked {
                left: 0,
                finished: false,
            },
            reusable,
        )
    } else if let Some(size) = length {
        (Mode::Length(size), reusable)
    } else if status == 204 || status == 304 {
        (Mode::Empty, reusable)
    } else {
        (Mode::Close, false)
    }
}

fn read_line(conn: &mut Conn) -> io::Result<String> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        let n = conn.read(&mut byte)?;
        if n == 0 {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "closed mid-chunk",
            ));
        }
        if byte[0] == b'\n' {
            break;
        }
        line.push(byte[0]);
        if line.len() > LINE_LIMIT {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "chunk line too long",
            ));
        }
    }
    while matches!(line.last(), Some(b'\r')) {
        line.pop();
    }
    Ok(String::from_utf8_lossy(&line).into_owned())
}

// A read that simply timed out (or was cut by a stop): a resend could reach a host that already took the request.
fn timed_out(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause.downcast_ref::<io::Error>().is_some_and(|io| {
            matches!(
                io.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            )
        })
    })
}

fn parse_chunk_size(line: &str) -> io::Result<u64> {
    let size = line.split(';').next().unwrap_or("").trim();
    u64::from_str_radix(size, 16).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("bad chunk size: `{line}`"),
        )
    })
}
