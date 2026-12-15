// The process gate: every external tool the file tools run goes through here. A child leads its own process group, so a stuck child dies with its whole tree instead of holding the call it belongs to.

use std::collections::HashMap;
use std::io::Write as _;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex, mpsc};
use std::time::{Duration, Instant};

use crate::platform::proc;
use crate::platform::stop::Stop;

// How many bytes of one stream a child may hand back.
const CAP: usize = 8 << 20;
// How long a stream may still hold bytes after the child itself is gone: a descendant that kept the write end open delays the drain, it never holds it.
const LINGER: Duration = Duration::from_secs(2);

// What one child handed back.
pub(crate) struct Ran {
    // Its exit code; `None` when a signal ended it or it was killed.
    pub(crate) code: Option<i32>,
    pub(crate) out: String,
    pub(crate) err: String,
    // Whether the turn's stop killed it.
    pub(crate) stopped: bool,
}

impl Ran {
    // First non-empty diagnostic line from stderr, falling back to stdout.
    pub(crate) fn first_line(&self) -> Option<String> {
        self.err
            .lines()
            .chain(self.out.lines())
            .find(|line| !line.trim().is_empty())
            .map(|line| line.trim().to_string())
    }

    // Human-readable failure summary for a child that exited without producing a structured report.
    pub(crate) fn failure(&self, tool: &str) -> String {
        let code = self
            .code
            .map_or_else(|| "a signal".to_string(), |c| c.to_string());
        match self.first_line() {
            Some(line) => format!("{tool} exited with {code}: {line}"),
            None => format!("{tool} exited with {code}"),
        }
    }
}

// Run one child to its end, or kill its whole group when the turn is stopped. The caller blocks on the child's exit alone; the stop ends that wait by killing the tree, so nothing here looks twice.
pub(crate) fn run(
    mut cmd: Command,
    input: Option<&[u8]>,
    stop: &Arc<Stop>,
) -> std::io::Result<Ran> {
    cmd.stdin(if input.is_some() {
        Stdio::piped()
    } else {
        Stdio::null()
    })
    .stdout(Stdio::piped())
    .stderr(Stdio::piped());
    let process = proc::Process::spawn(proc::Origin::Tool, &mut cmd)?;

    // The input goes down a thread of its own: a child that reads late must not hold this call.
    if let Some(bytes) = input {
        let mut stdin = process.take_stdin().expect("stdin is piped");
        let owned = bytes.to_vec();
        let _ = std::thread::Builder::new()
            .name("mypi-gate-in".into())
            .spawn(move || {
                let _ = stdin.write_all(&owned);
            });
    }
    let (out_tx, out_rx) = mpsc::channel();
    let (err_tx, err_rx) = mpsc::channel();
    drain(process.take_stdout().expect("stdout is piped"), out_tx);
    drain(process.take_stderr().expect("stderr is piped"), err_tx);

    // Whether the turn's stop ended the tree.
    let killed = Arc::new(AtomicBool::new(false));
    // A stop kills the tree; the blocked wait below returns the moment the leader has gone.
    let hook = {
        let process = process.clone();
        let killed = killed.clone();
        stop.on_stop(move || {
            killed.store(true, Ordering::SeqCst);
            process.stop();
        })
    };
    // The one wait: the child's own exit. The stop ends it by killing the tree.
    let status = match process.wait() {
        Ok(status) => Some(status),
        Err(e) => {
            process.stop();
            let _ = process.wait_timeout(proc::KILL_LIMIT);
            return Err(e);
        }
    };
    drop(hook);
    Ok(Ran {
        code: status.and_then(|status| status.code()),
        out: collect(out_rx),
        err: collect(err_rx),
        stopped: killed.load(Ordering::SeqCst),
    })
}

// Read one stream to its end on a thread of its own: a child that talks past the pipe's buffer must never block on a reader that is not there yet. Each piece goes over the channel as it lands, so a stream that outlives the child still shows what it had.
fn drain(pipe: impl std::io::Read + Send + 'static, tx: mpsc::Sender<String>) {
    std::thread::Builder::new()
        .name("mypi-gate-out".into())
        .spawn(move || {
            use std::io::Read as _;
            let mut rdr = std::io::BufReader::new(pipe);
            let mut raw = [0u8; 8192];
            let mut kept = 0usize;
            while let Ok(n) = rdr.read(&mut raw) {
                if n == 0 {
                    break;
                }
                if kept >= CAP {
                    continue;
                }
                let take = n.min(CAP - kept);
                kept += take;
                if tx
                    .send(String::from_utf8_lossy(&raw[..take]).into_owned())
                    .is_err()
                {
                    return;
                }
            }
        })
        .expect("a reader thread");
}

// What a stream had to say, taken for up to `LINGER` once the child itself is gone.
fn collect(rx: mpsc::Receiver<String>) -> String {
    let deadline = Instant::now() + LINGER;
    let mut text = String::new();
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return text;
        }
        match rx.recv_timeout(left) {
            Ok(chunk) => text.push_str(&chunk),
            Err(_) => return text,
        }
    }
}

// A program of a toolchain: next to this executable first, then whatever PATH holds.
pub(crate) fn beside(name: &str) -> PathBuf {
    let named = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let near = dir.join(&named);
        if near.is_file() {
            return near;
        }
    }
    PathBuf::from(named)
}

// Cached executable lookup: next to this binary first, then walking PATH.
pub(crate) fn program(name: &str) -> Option<PathBuf> {
    static FOUND: LazyLock<Mutex<HashMap<String, Option<PathBuf>>>> =
        LazyLock::new(|| Mutex::new(HashMap::new()));
    if let Some(hit) = FOUND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(name)
    {
        return hit.clone();
    }
    let near = beside(name);
    let found = near.is_file().then_some(near).or_else(|| on_path(name));
    FOUND
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(name.to_string(), found.clone());
    found
}

fn on_path(name: &str) -> Option<PathBuf> {
    let named = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_string()
    };
    let dirs = std::env::var_os("PATH")?;
    std::env::split_paths(&dirs)
        .map(|dir| dir.join(&named))
        .find(|candidate| candidate.is_file())
}
