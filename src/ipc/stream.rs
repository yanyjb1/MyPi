// The server's wire pump: accept loop, per-connection reader/writer threads, and disconnect guard.

use std::io::{self, BufReader, BufWriter, Write};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

use crate::ipc::contract::{Frame, Outgoing};
use crate::ipc::line::{self, Lines};
use crate::ipc::transport::{Listener, Stream};

// Fixed streaming write buffer per connection so large replies never materialize a contiguous `Vec<u8>`.
const WRITE_BUF: usize = 16 * 1024;

// A frame whose line runs past this many bytes leaves a heap block worth trimming once it is sent; the small streaming frames stay under it and must not pay a trim apiece.
const BULK: usize = 64 * 1024;

// Cap coalesced frames per flush so a continuous burst still reaches the peer promptly.
const FLUSH_BATCH: usize = 64;

// Backend hooks driven by `serve_loop` for one local IPC server (MyPi server or ACP client bridge).
pub(crate) trait Handler: Send + Sync + 'static {
    type Conn;
    fn connect(&self) -> (Self::Conn, Receiver<Outgoing>);
    fn receive(&self, conn: &Self::Conn, frame: Frame) -> Option<Outgoing>;
    fn send(&self, conn: &Self::Conn, out: Outgoing) -> bool;
    fn disconnect(&self, conn: &Self::Conn);
}

// Accept connections until `stopping` is set or the listener closes, spawning one reader + writer per connection.
pub(crate) fn serve_loop<H: Handler>(
    prefix: &'static str,
    listener: Listener,
    handler: Arc<H>,
    stopping: Arc<AtomicBool>,
) {
    let mut next = 0u64;
    loop {
        if stopping.load(Ordering::Acquire) {
            return;
        }
        let stream = match listener.accept() {
            Ok(stream) => stream,
            Err(e) => {
                eprintln!("mypi: {prefix} accept: {e}");
                return;
            }
        };
        if stopping.load(Ordering::Acquire) {
            return;
        }
        next += 1;
        let handler = Arc::clone(&handler);
        if let Err(e) = std::thread::Builder::new()
            .name(format!("{prefix}-conn-{next}"))
            .spawn(move || handle(prefix, stream, handler, next))
        {
            eprintln!("mypi: cannot start {prefix} connection {next}: {e}");
        }
    }
}

fn handle<H: Handler>(prefix: &'static str, stream: Stream, handler: Arc<H>, id: u64) {
    let (conn, queue) = handler.connect();
    let guard = Guard {
        handler: &*handler,
        conn,
    };
    let out = BufWriter::with_capacity(WRITE_BUF, stream.clone());
    if let Err(e) = std::thread::Builder::new()
        .name(format!("{prefix}-write-{id}"))
        .spawn(move || write(out, queue))
    {
        eprintln!("mypi: cannot start {prefix} connection {id}'s writer: {e}");
        return;
    }

    let mut lines = Lines::new(BufReader::new(stream));
    loop {
        let raw = match lines.next_line() {
            Ok(Some(raw)) => raw,
            Ok(None) => break,
            Err(e) => {
                eprintln!("mypi: {prefix} connection {id}: {e}");
                break;
            }
        };
        let frame: Frame = match line::decode(&raw) {
            Ok(frame) => frame,
            Err(e) => {
                eprintln!("mypi: {prefix} connection {id}: {e}");
                break;
            }
        };
        if let Some(answer) = handler.receive(&guard.conn, frame)
            && !handler.send(&guard.conn, answer)
        {
            break;
        }
    }
}

struct Guard<'a, H: Handler> {
    handler: &'a H,
    conn: H::Conn,
}

impl<H: Handler> Drop for Guard<'_, H> {
    fn drop(&mut self) {
        self.handler.disconnect(&self.conn);
    }
}

struct CountingWriter<'a, W> {
    inner: &'a mut W,
    written: usize,
}

impl<W: Write> Write for CountingWriter<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.inner.write(buf)?;
        self.written += n;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

// Write one connection's queue until it closes.
pub(crate) fn write(mut out: BufWriter<Stream>, queue: Receiver<Outgoing>) {
    while let Ok(first) = queue.recv() {
        let mut current = first;
        let mut count = 0usize;
        let mut reclaim = false;
        let mut failed = false;
        let mut closed = false;
        loop {
            let mut counted = CountingWriter {
                inner: &mut out,
                written: 0,
            };
            if let Err(e) = current.write_to(&mut counted) {
                if e.kind() == io::ErrorKind::InvalidData {
                    eprintln!("mypi: ipc write: {e}");
                }
                failed = true;
                break;
            }
            if counted.written >= BULK {
                reclaim = true;
            }
            count += 1;
            if count >= FLUSH_BATCH {
                break;
            }
            match queue.try_recv() {
                Ok(next) => current = next,
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    closed = true;
                    break;
                }
            }
        }
        if failed || out.flush().is_err() {
            break;
        }
        // A big answer (a whole session's history, a batch of blocks) is dead once it is on the wire; its memory goes back to the system now instead of waiting for an unrelated trim.
        if reclaim {
            crate::platform::mem::reclaim();
        }
        if closed {
            break;
        }
    }
    // However this ended, the connection is over: wake the read half instead of leaving it blocked on a peer that is already gone.
    out.get_ref().shutdown();
}
