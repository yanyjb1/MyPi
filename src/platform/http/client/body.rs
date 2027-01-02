// Streaming HTTP/1.1 response body reader: fixed-length, chunked, empty, or read-to-close with keep-alive drain on drop.

use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::wire::{Conn, parse_chunk_size, read_line};
use crate::platform::stop::Hook;

// The response body as a Reader: length, chunked, or up to close. Draining it to the end leaves the connection reusable.
pub struct Body {
    shared: Arc<Shared>,
    mode: Mode,
    // Held for as long as the body: dropping it unregisters the interrupt that shuts the socket.
    _hook: Option<Hook>,
    done: bool,
    reusable: bool,
}

pub(super) enum Mode {
    Empty,
    Length(u64),
    Chunked { left: u64, finished: bool },
    Close,
}

pub(super) struct Shared {
    pub(super) conn: Mutex<Option<Conn>>,
    pub(super) alive: AtomicBool,
}

impl Body {
    pub(super) fn new(
        shared: Arc<Shared>,
        mode: Mode,
        hook: Option<Hook>,
        reusable: bool,
    ) -> Self {
        Self {
            shared,
            mode,
            _hook: hook,
            done: false,
            reusable,
        }
    }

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
