// The WebSocket under both drivers: one request in flight, ids matched, a stop waking the wait.

use crate::browser::halt;
use crate::platform::ws::{self, Message};
use anyhow::{Context as _, anyhow};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// The two ids no request reaches: one ends the wait, the other says the socket is gone.
const ABORT: u64 = u64::MAX;
const RESET: u64 = u64::MAX - 1;

// How long the pump sleeps on a socket with nothing to read before it looks at the outbox again.
const TICK: Duration = Duration::from_millis(10);

type Inbox = Sender<(u64, Value)>;

// The mark that tells one page's stop from another's on a socket they share.
static MARKS: AtomicU64 = AtomicU64::new(1);

// One page's stop: the flag every connection of it reads, and the wire of the one that is live now.
pub(crate) struct Knocker {
    mark: u64,
    woken: AtomicBool,
    wake: Mutex<Option<Inbox>>,
}

impl Knocker {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            mark: MARKS.fetch_add(1, Ordering::Relaxed),
            woken: AtomicBool::new(false),
            wake: Mutex::new(None),
        })
    }

    // Each connection parks its inbox here, so a stop reaches the wait holding the wire now.
    fn attach(&self, wake: Inbox) {
        *self.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(wake);
    }

    // End the call waiting on this wire, and every call that would follow, on any connection.
    pub(crate) fn abort(&self) {
        self.woken.store(true, Ordering::Release);
        if let Some(wake) = self.wake.lock().unwrap_or_else(|e| e.into_inner()).clone() {
            let _ = wake.send((ABORT, json!(self.mark)));
        }
    }

    pub(crate) fn aborted(&self) -> bool {
        self.woken.load(Ordering::Acquire)
    }
}

// A request-and-answer pipe over one socket; CDP and BiDi differ only in what an answer holds.
pub(crate) struct Wire {
    next_id: u64,
    feed: Inbox, // this wire's own inbox, so a page's stop can be pointed at it
    inbox: Receiver<(u64, Value)>,
    outbox: Sender<Message>,
    plate: Mutex<Arc<Knocker>>, // the page whose stop this socket answers for now
    _pump: std::thread::JoinHandle<()>,
}

impl Wire {
    // `knocker` belongs to the page: a stop that cut one connection also ends its replacement.
    pub(crate) fn connect(ws_url: &str, knocker: Arc<Knocker>) -> anyhow::Result<Wire> {
        let (mut reader, mut writer) =
            ws::connect(ws_url).with_context(|| format!("connecting {ws_url}"))?;
        reader.set_read_timeout(Some(TICK))?;

        let (in_tx, in_rx) = channel::<(u64, Value)>();
        let (out_tx, out_rx) = channel::<Message>();
        knocker.attach(in_tx.clone());

        // The pump owns the socket; the tick only paces its looks at the outbox, and a dropped handle ends it.
        let heard = in_tx.clone();
        let pump = std::thread::Builder::new()
            .name("browser-wire".to_string())
            .spawn(move || {
                'pump: loop {
                    loop {
                        match out_rx.try_recv() {
                            Ok(message) => {
                                if writer.send(message).is_err() {
                                    break 'pump;
                                }
                            }
                            // Nothing will be queued again: shut the socket instead of waking on it.
                            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                                let _ = writer.close();
                                break 'pump;
                            }
                            Err(std::sync::mpsc::TryRecvError::Empty) => break,
                        }
                    }
                    let frame = match reader.read() {
                        Ok(Message::Text(text)) => text,
                        Ok(Message::Ping(data)) => {
                            if writer.send(Message::Pong(data)).is_err() {
                                break 'pump;
                            }
                            continue;
                        }
                        Ok(Message::Close) => break 'pump,
                        Ok(_) => continue,
                        // The read timeout that lets an idle pump check the outbox is not a close.
                        Err(e)
                            if e.kind() == std::io::ErrorKind::WouldBlock
                                || e.kind() == std::io::ErrorKind::TimedOut =>
                        {
                            continue;
                        }
                        Err(_) => break 'pump,
                    };
                    if let Ok(value) = serde_json::from_str::<Value>(&frame) {
                        let id = value.get("id").and_then(Value::as_u64).unwrap_or(0);
                        if heard.send((id, value)).is_err() {
                            break 'pump;
                        }
                    }
                }
                // The socket is gone: the inbox outlives it, so the death is said here rather than by each call's timeout.
                let _ = heard.send((RESET, Value::Null));
            })
            .expect("cannot start the browser wire thread");

        Ok(Wire {
            next_id: 0,
            feed: in_tx,
            inbox: in_rx,
            outbox: out_tx,
            plate: Mutex::new(knocker),
            _pump: pump,
        })
    }

    // Point a page's stop at this socket, so an abort lands on the wait it is about to hold. A socket
    // several tabs share is pointed at the tab calling now, and the mark tells their stops apart.
    pub(crate) fn watch(&self, knocker: &Arc<Knocker>) {
        knocker.attach(self.feed.clone());
        *self.plate.lock().unwrap_or_else(|e| e.into_inner()) = knocker.clone();
    }

    pub(crate) fn call(
        &mut self,
        method: &str,
        params: Value,
        timeout: Duration,
    ) -> anyhow::Result<Value> {
        let page = self.plate.lock().unwrap_or_else(|e| e.into_inner()).clone();
        if page.aborted() {
            return Err(halt::Stopped.into());
        }
        self.next_id += 1;
        let id = self.next_id;
        let message = json!({"id": id, "method": method, "params": params});
        self.outbox
            .send(Message::Text(message.to_string()))
            .map_err(|_| anyhow!(halt::Reset))?;

        let deadline = Instant::now() + timeout;
        loop {
            let left = deadline.saturating_duration_since(Instant::now());
            let (got, value) = self.inbox.recv_timeout(left).map_err(|e| match e {
                RecvTimeoutError::Disconnected => anyhow!(halt::Reset),
                RecvTimeoutError::Timeout => anyhow!(halt::Silent),
            })?;
            if got == ABORT {
                // A stop wakes every wait on the socket it reaches; only its own page's wait ends.
                if value.as_u64() == Some(page.mark) {
                    return Err(halt::Stopped.into());
                }
                continue;
            }
            if got == RESET {
                return Err(halt::Reset.into());
            }
            // An event is what a caller waiting on the wire sees apart from answers.
            if got == id {
                return answer(method, value);
            }
        }
    }
}

// A node or a context named before the page moved on is gone, not a protocol fault.
fn answer(method: &str, value: Value) -> anyhow::Result<Value> {
    if let Some(error) = value.get("error") {
        let text = error.to_string();
        if text.contains("Could not find node")
            || text.contains("No node with given id")
            || text.contains("no such frame")
            || text.contains("unknown context")
            || text.contains("no such execution context")
            || text.contains("Cannot find context")
        {
            return Err(anyhow!(halt::Missing));
        }
        return Err(anyhow!("{method} failed: {error}"));
    }
    match value.get("result") {
        Some(result) => Ok(result.clone()),
        None => Ok(Value::Null),
    }
}
