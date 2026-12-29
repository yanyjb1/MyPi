// Minimal RFC 6455 WebSocket framing and plain TCP handshake, without external dependencies.

use std::io::{self, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use super::{base64, entropy};

const GUID: &str = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";
const MAX_HANDSHAKE_BYTES: usize = 16 * 1024;
const MAX_MESSAGE_BYTES: usize = 64 * 1024 * 1024;

pub enum Message {
    Text(String),
    Binary(Vec<u8>),
    Ping(Vec<u8>),
    Pong(Vec<u8>),
    Close,
}

pub struct Reader {
    stream: TcpStream,
    buf: Vec<u8>,
    pos: usize, // unread cursor inside buf; kept intact across read timeouts
    expect_masked: bool,
    frag_op: Option<u8>,
    frag_buf: Vec<u8>,
}

pub struct Writer {
    stream: TcpStream,
    mask: bool,
}

// RFC 6455 Sec-WebSocket-Accept value for a client's Sec-WebSocket-Key header.
pub fn accept_key(client_key: &str) -> String {
    let mut input = Vec::with_capacity(client_key.len() + GUID.len());
    input.extend_from_slice(client_key.trim().as_bytes());
    input.extend_from_slice(GUID.as_bytes());
    base64::encode(&sha1(&input))
}

// Open a plain `ws://` client connection and perform the HTTP/1.1 Upgrade handshake.
pub fn connect(ws_url: &str) -> io::Result<(Reader, Writer)> {
    let (addr, host_hdr, path) = parse_ws_url(ws_url)?;
    // Blocking TCP connect and handshake against a local browser debugging port.
    let mut stream = TcpStream::connect(&addr)?;
    let mut nonce = [0u8; 16];
    for chunk in nonce.chunks_exact_mut(4) {
        chunk.copy_from_slice(&entropy::u32().to_ne_bytes());
    }
    let key = base64::encode(&nonce);
    let req = format!(
        "GET {path} HTTP/1.1\r\nHost: {host_hdr}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n"
    );
    stream.write_all(req.as_bytes())?;
    stream.flush()?;

    let mut resp = Vec::new();
    let mut tmp = [0u8; 1024];
    let head_end = loop {
        if let Some(at) = find_header_end(&resp) {
            break at;
        }
        if resp.len() >= MAX_HANDSHAKE_BYTES {
            return Err(io::Error::new(
                ErrorKind::InvalidData,
                "ws handshake too large",
            ));
        }
        let n = stream.read(&mut tmp)?;
        if n == 0 {
            return Err(io::Error::new(
                ErrorKind::UnexpectedEof,
                "ws handshake closed",
            ));
        }
        resp.extend_from_slice(&tmp[..n]);
    };

    let head = std::str::from_utf8(&resp[..head_end])
        .map_err(|_| io::Error::new(ErrorKind::InvalidData, "ws handshake not utf-8"))?;
    let mut lines = head.split("\r\n");
    let status = lines.next().unwrap_or("");
    if !status.contains(" 101 ") && !status.ends_with(" 101") {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            format!("ws handshake rejected: {status}"),
        ));
    }
    let expected = accept_key(&key);
    let mut accepted = false;
    for line in lines {
        if let Some((name, val)) = line.split_once(':')
            && name.trim().eq_ignore_ascii_case("sec-websocket-accept")
            && val.trim() == expected
        {
            accepted = true;
        }
    }
    if !accepted {
        return Err(io::Error::new(
            ErrorKind::InvalidData,
            "bad sec-websocket-accept",
        ));
    }

    let leftover = resp[head_end + 4..].to_vec();
    let write_stream = stream.try_clone()?;
    Ok((
        Reader::new(stream, leftover, false),
        Writer::new(write_stream, true),
    ))
}

impl Reader {
    pub fn new(stream: TcpStream, initial: Vec<u8>, expect_masked: bool) -> Self {
        Self {
            stream,
            buf: initial,
            pos: 0,
            expect_masked,
            frag_op: None,
            frag_buf: Vec::new(),
        }
    }

    pub fn set_read_timeout(&self, dur: Option<Duration>) -> io::Result<()> {
        self.stream.set_read_timeout(dur)
    }

    // Read the next complete WebSocket message; preserves buffered bytes if a read timeout fires mid-frame.
    pub fn read(&mut self) -> io::Result<Message> {
        loop {
            self.fill_to(2)?;
            let b0 = self.buf[self.pos];
            let b1 = self.buf[self.pos + 1];
            let fin = (b0 & 0x80) != 0;
            let opcode = b0 & 0x0f;
            let masked = (b1 & 0x80) != 0;
            if masked != self.expect_masked {
                return Err(io::Error::new(
                    ErrorKind::InvalidData,
                    "unexpected ws mask bit",
                ));
            }

            let len7 = b1 & 0x7f;
            let (mut hdr_len, payload_len) = match len7 {
                0..=125 => (2usize, len7 as usize),
                126 => {
                    self.fill_to(4)?;
                    let n = u16::from_be_bytes([self.buf[self.pos + 2], self.buf[self.pos + 3]]);
                    (4usize, n as usize)
                }
                _ => {
                    self.fill_to(10)?;
                    let mut raw = [0u8; 8];
                    raw.copy_from_slice(&self.buf[self.pos + 2..self.pos + 10]);
                    let n = u64::from_be_bytes(raw);
                    if n > MAX_MESSAGE_BYTES as u64 {
                        return Err(io::Error::new(ErrorKind::InvalidData, "ws frame too large"));
                    }
                    (10usize, n as usize)
                }
            };
            if payload_len > MAX_MESSAGE_BYTES {
                return Err(io::Error::new(ErrorKind::InvalidData, "ws frame too large"));
            }
            if masked {
                hdr_len += 4;
            }
            let total = hdr_len
                .checked_add(payload_len)
                .ok_or_else(|| io::Error::new(ErrorKind::InvalidData, "ws frame overflow"))?;
            self.fill_to(total)?;

            let mut data = self.buf[self.pos + hdr_len..self.pos + total].to_vec();
            if masked {
                let mask = [
                    self.buf[self.pos + hdr_len - 4],
                    self.buf[self.pos + hdr_len - 3],
                    self.buf[self.pos + hdr_len - 2],
                    self.buf[self.pos + hdr_len - 1],
                ];
                for (i, byte) in data.iter_mut().enumerate() {
                    *byte ^= mask[i & 3];
                }
            }
            self.pos += total;
            if self.pos == self.buf.len() {
                self.buf.clear();
                self.pos = 0;
            } else if self.pos >= 65536 {
                self.buf.drain(..self.pos);
                self.pos = 0;
            }

            if opcode >= 8 {
                if !fin || payload_len > 125 {
                    return Err(io::Error::new(
                        ErrorKind::InvalidData,
                        "invalid ws control frame",
                    ));
                }
                return match opcode {
                    8 => Ok(Message::Close),
                    9 => Ok(Message::Ping(data)),
                    10 => Ok(Message::Pong(data)),
                    _ => Err(io::Error::new(
                        ErrorKind::InvalidData,
                        "unknown ws control opcode",
                    )),
                };
            }

            match opcode {
                0 => {
                    let Some(op) = self.frag_op else {
                        return Err(io::Error::new(
                            ErrorKind::InvalidData,
                            "unexpected ws continuation",
                        ));
                    };
                    if self.frag_buf.len() + data.len() > MAX_MESSAGE_BYTES {
                        return Err(io::Error::new(
                            ErrorKind::InvalidData,
                            "ws message too large",
                        ));
                    }
                    self.frag_buf.extend_from_slice(&data);
                    if fin {
                        self.frag_op = None;
                        let full = std::mem::take(&mut self.frag_buf);
                        return finish_data(op, full);
                    }
                }
                1 | 2 => {
                    if self.frag_op.is_some() {
                        return Err(io::Error::new(
                            ErrorKind::InvalidData,
                            "interleaved ws data frame",
                        ));
                    }
                    if fin {
                        return finish_data(opcode, data);
                    }
                    self.frag_op = Some(opcode);
                    self.frag_buf = data;
                }
                _ => return Err(io::Error::new(ErrorKind::InvalidData, "unknown ws opcode")),
            }
        }
    }

    fn fill_to(&mut self, needed: usize) -> io::Result<()> {
        let mut tmp = [0u8; 8192];
        while self.buf.len() - self.pos < needed {
            // Blocking read (bounded by socket read timeout when set by caller).
            let n = self.stream.read(&mut tmp)?;
            if n == 0 {
                return Err(io::Error::new(ErrorKind::UnexpectedEof, "ws peer closed"));
            }
            self.buf.extend_from_slice(&tmp[..n]);
        }
        Ok(())
    }
}

impl Writer {
    pub fn new(stream: TcpStream, mask: bool) -> Self {
        Self { stream, mask }
    }

    pub fn send(&mut self, msg: Message) -> io::Result<()> {
        let (opcode, payload): (u8, &[u8]) = match &msg {
            Message::Text(s) => (1, s.as_bytes()),
            Message::Binary(b) => (2, b.as_slice()),
            Message::Ping(b) => (9, b.as_slice()),
            Message::Pong(b) => (10, b.as_slice()),
            Message::Close => (8, &[]),
        };
        let mut hdr = [0u8; 14];
        hdr[0] = 0x80 | opcode;
        let mask_bit = if self.mask { 0x80 } else { 0 };
        let mut hdr_len = if payload.len() < 126 {
            hdr[1] = mask_bit | (payload.len() as u8);
            2
        } else if payload.len() <= u16::MAX as usize {
            hdr[1] = mask_bit | 126;
            hdr[2..4].copy_from_slice(&(payload.len() as u16).to_be_bytes());
            4
        } else {
            hdr[1] = mask_bit | 127;
            hdr[2..10].copy_from_slice(&(payload.len() as u64).to_be_bytes());
            10
        };

        if self.mask {
            let mask = entropy::u32().to_ne_bytes();
            hdr[hdr_len..hdr_len + 4].copy_from_slice(&mask);
            hdr_len += 4;
            self.stream.write_all(&hdr[..hdr_len])?;
            let mut chunk_buf = [0u8; 4096];
            let mut offset = 0usize;
            while offset < payload.len() {
                let take = (payload.len() - offset).min(chunk_buf.len());
                for i in 0..take {
                    chunk_buf[i] = payload[offset + i] ^ mask[(offset + i) & 3];
                }
                self.stream.write_all(&chunk_buf[..take])?;
                offset += take;
            }
        } else {
            self.stream.write_all(&hdr[..hdr_len])?;
            self.stream.write_all(payload)?;
        }
        self.stream.flush()
    }

    pub fn close(&mut self) -> io::Result<()> {
        self.send(Message::Close)
    }
}

fn finish_data(opcode: u8, data: Vec<u8>) -> io::Result<Message> {
    if opcode == 1 {
        let text = String::from_utf8(data)
            .map_err(|_| io::Error::new(ErrorKind::InvalidData, "ws text not utf-8"))?;
        Ok(Message::Text(text))
    } else {
        Ok(Message::Binary(data))
    }
}

fn parse_ws_url(raw: &str) -> io::Result<(String, String, String)> {
    let Some(rest) = raw.strip_prefix("ws://") else {
        return Err(io::Error::new(
            ErrorKind::InvalidInput,
            format!("only ws:// is supported: {raw}"),
        ));
    };
    let (authority, path) = match rest.find('/') {
        Some(at) => (&rest[..at], &rest[at..]),
        None => (rest, "/"),
    };
    if authority.is_empty() {
        return Err(io::Error::new(ErrorKind::InvalidInput, "empty ws host"));
    }
    let addr = if authority.starts_with('[') {
        if authority.contains("]:") {
            authority.to_string()
        } else {
            format!("{authority}:80")
        }
    } else if authority.contains(':') {
        authority.to_string()
    } else {
        format!("{authority}:80")
    };
    Ok((addr, authority.to_string(), path.to_string()))
}

fn find_header_end(buf: &[u8]) -> Option<usize> {
    buf.windows(4).position(|w| w == b"\r\n\r\n")
}

// RFC 3174 SHA-1, used exclusively for the WebSocket Sec-WebSocket-Accept handshake header.
fn sha1(input: &[u8]) -> [u8; 20] {
    let mut h = [
        0x6745_2301u32,
        0xEFCD_AB89,
        0x98BA_DCFE,
        0x1032_5476,
        0xC3D2_E1F0,
    ];
    let bit_len = (input.len() as u64) * 8;
    let mut msg = Vec::with_capacity(input.len() + 72);
    msg.extend_from_slice(input);
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bit_len.to_be_bytes());

    let mut w = [0u32; 80];
    for chunk in msg.chunks_exact(64) {
        for (i, word) in chunk.chunks_exact(4).enumerate() {
            w[i] = u32::from_be_bytes([word[0], word[1], word[2], word[3]]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let [mut a, mut b, mut c, mut d, mut e] = h;
        for (i, &wi) in w.iter().enumerate() {
            let (f, k) = match i {
                0..=19 => ((b & c) | ((!b) & d), 0x5A82_7999u32),
                20..=39 => (b ^ c ^ d, 0x6ED9_EBA1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8F1B_BCDC),
                _ => (b ^ c ^ d, 0xCA62_C1D6),
            };
            let temp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(wi);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = temp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }

    let mut out = [0u8; 20];
    for (dst, &val) in out.chunks_exact_mut(4).zip(&h) {
        dst.copy_from_slice(&val.to_be_bytes());
    }
    out
}
