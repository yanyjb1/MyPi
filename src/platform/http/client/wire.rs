// TCP/TLS transport dialing and HTTP/1.1 request/response wire encoding and framing helpers.

use std::io::{self, BufWriter, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::{Arc, LazyLock};
use std::time::Duration;

use anyhow::{Context as _, anyhow, bail};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, RootCertStore, StreamOwned};

use super::body::Mode;
use super::connector::{Request, RequestBody};

// How long a connect attempt may take before the host is called unreachable.
const CONNECT: Duration = Duration::from_secs(30);
// A guard against a host that never closes a head or a chunk-size line.
const LINE_LIMIT: usize = 64 * 1024;
// Match one full TLS record (16 KiB) when streaming a request body onto the wire.
const STREAM_BUF: usize = 16 * 1024;

pub(super) enum Conn {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Conn {
    pub(super) fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(stream) => stream.read(buf),
            Conn::Tls(stream) => stream.read(buf),
        }
    }

    pub(super) fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        match self {
            Conn::Plain(stream) => stream.write(buf),
            Conn::Tls(stream) => stream.write(buf),
        }
    }

    pub(super) fn write_all(&mut self, buf: &[u8]) -> io::Result<()> {
        match self {
            Conn::Plain(stream) => stream.write_all(buf),
            Conn::Tls(stream) => stream.write_all(buf),
        }
    }

    pub(super) fn flush(&mut self) -> io::Result<()> {
        match self {
            Conn::Plain(stream) => stream.flush(),
            Conn::Tls(stream) => stream.flush(),
        }
    }

    // A clone of the socket under the TLS layer, so a stop can cut a read already blocked on it.
    pub(super) fn raw(&self) -> io::Result<TcpStream> {
        match self {
            Conn::Plain(stream) => stream.try_clone(),
            Conn::Tls(stream) => stream.get_ref().try_clone(),
        }
    }
}

pub(super) struct Target {
    pub(super) tls: bool,
    pub(super) host: String,
    pub(super) port: u16,
    pub(super) path: String,
}

pub(super) fn parse_url(url: &str) -> anyhow::Result<Target> {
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

pub(super) fn dial(target: &Target, timeout: Option<Duration>) -> anyhow::Result<Conn> {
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

pub(super) fn write_request(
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

pub(super) fn read_head(conn: &mut Conn) -> anyhow::Result<(u16, Vec<(String, String)>)> {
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

pub(super) fn classify(headers: &[(String, String)], status: u16, keep_alive: bool) -> (Mode, bool) {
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

pub(super) fn read_line(conn: &mut Conn) -> io::Result<String> {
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
pub(super) fn timed_out(error: &anyhow::Error) -> bool {
    error.chain().any(|cause| {
        cause.downcast_ref::<io::Error>().is_some_and(|io| {
            matches!(
                io.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            )
        })
    })
}

pub(super) fn parse_chunk_size(line: &str) -> io::Result<u64> {
    let size = line.split(';').next().unwrap_or("").trim();
    u64::from_str_radix(size, 16).map_err(|_| {
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("bad chunk size: `{line}`"),
        )
    })
}
