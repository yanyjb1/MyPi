// The server's writing half: one frame per line, until the queue closes or the socket dies.

use std::io::{BufWriter, Write};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use crate::ipc::contract::Frame;
use crate::ipc::line;
use crate::ipc::transport::Stream;

// A frame whose line runs past this many bytes leaves a heap block worth trimming once it is sent; the small streaming frames stay under it and must not pay a trim apiece.
const BULK: usize = 64 * 1024;

// Write one connection's queue until it closes.
pub(crate) fn write(mut out: BufWriter<Stream>, queue: Receiver<Arc<Frame>>) {
    for frame in queue {
        let bytes = match line::encode(frame.as_ref()) {
            Ok(bytes) => bytes,
            Err(e) => {
                eprintln!("mypi: ipc write: {e}");
                break;
            }
        };
        let bulk = bytes.len() >= BULK;
        if out.write_all(&bytes).and_then(|()| out.flush()).is_err() {
            break;
        }
        // A big answer (a whole session's history, a batch of blocks) is dead once it is on the wire; its line bytes and the frame go back to the system now instead of waiting for an unrelated trim.
        if bulk {
            drop(bytes);
            drop(frame);
            crate::platform::mem::reclaim();
        }
    }
    // However this ended, the connection is over: wake the read half instead of leaving it
    // blocked on a peer that is already gone.
    out.get_ref().shutdown();
}
