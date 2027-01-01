// The doorbell the loop sleeps on: terminal input, a stop signal, a server frame, or a timeout.

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use anyhow::{Context, Result};
use serde_json::json;

use crate::platform::signal;
use crate::ui::session::Frame;
use crate::ui::session::Session;
use crate::ui::tui::term;

// How many things one wake hands over before it looks again.
const BATCH: usize = 256;

// What woke the loop.
pub enum Woke {
    Input(term::Input),
    Stop(i32),
    Frame(Frame),
}

// Every door feeds one queue, so the loop sleeps on a single wait instead of polling.
pub struct Bell {
    rx: Receiver<Woke>,
}

impl Bell {
    // Ring on any door: the terminal, a stop signal, or a frame from the server.
    pub fn open(session: Arc<Session>) -> Result<Bell> {
        let (tx, rx) = mpsc::channel();

        // Terminal: reading blocks on the tty, so a whole thread keeps this door.
        let term_tx = tx.clone();
        std::thread::Builder::new()
            .name("tui-term".to_string())
            .spawn(move || {
                while let Some(input) = term::read() {
                    if term_tx.send(Woke::Input(input)).is_err() {
                        return;
                    }
                }
            })
            .context("cannot start the terminal door")?;

        // Signals: their own thread rings the doorbell on each stop signal.
        let signal_tx = tx.clone();
        signal::watch(move |sig| signal_tx.send(Woke::Stop(sig)).is_ok())
            .context("cannot start the signal door")?;

        // Frames: the server push or answer wakes the loop; a dead read half wakes it once.
        let frame_tx = tx.clone();
        std::thread::Builder::new()
            .name("tui-frame".to_string())
            .spawn(move || {
                loop {
                    match session.next() {
                        Some(frame) => {
                            if frame_tx.send(Woke::Frame(frame)).is_err() {
                                return;
                            }
                        }
                        None => {
                            let _ = frame_tx.send(Woke::Frame(Frame::new(
                                "local",
                                "disconnected",
                                json!({}),
                            )));
                            return;
                        }
                    }
                }
            })
            .context("cannot start the frame door")?;

        drop(tx);
        Ok(Bell { rx })
    }

    // Everything that happened, waiting up to `timeout` for the first; `None` waits forever.
    pub fn wait(&self, timeout: Option<Duration>) -> Vec<Woke> {
        let mut out = Vec::new();
        match timeout {
            None => {
                if let Ok(woke) = self.rx.recv() {
                    out.push(woke);
                }
            }
            Some(limit) => match self.rx.recv_timeout(limit) {
                Ok(woke) => out.push(woke),
                Err(_) => return out,
            },
        }
        while out.len() < BATCH {
            match self.rx.try_recv() {
                Ok(woke) => out.push(woke),
                Err(_) => break,
            }
        }
        out
    }
}
