// The server's half of the wire: the database lock, the listener, one reader and one writer per connection. Every frame, including hello and bye, goes to `crate::server::api::Api`.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};

use crate::ipc::contract::{Frame, Outgoing};
use crate::ipc::endpoint::{self, Endpoint};
use crate::ipc::stream;
use crate::ipc::transport::{self, Listener};
use crate::server::api::{Api, Conn};

// A connection is watched for silence this long before the server may stop.
const GRACE: Duration = Duration::from_millis(300);

// How long a server with no front end yet waits for one before it stops on its own.
const BOOT: Duration = Duration::from_secs(10);

// The database lock, held while this process is the server.
pub struct Claim(#[allow(dead_code)] File);

// The sidecar carries the single-server lock: Windows range locks are mandatory, so locking the database itself would break SQLite's reads, and the file stays behind or a later server could race an already-opened one.
fn lock_path(db: &Path) -> PathBuf {
    let mut name = db.as_os_str().to_owned();
    name.push(".lock");
    PathBuf::from(name)
}

// Try to become this database's server. `None` = somebody else already is.
pub fn claim(db: &Path) -> Result<Option<Claim>> {
    if let Some(dir) = db.parent() {
        std::fs::create_dir_all(dir).with_context(|| format!("cannot create {}", dir.display()))?;
    }
    let lock = lock_path(db);
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .open(&lock)
        .with_context(|| format!("cannot open {}", lock.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(Claim(file))),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => {
            Err(e).with_context(|| format!("cannot lock {}", lock.display()))
        }
    }
}

// A listener that is ready to take front ends.
pub struct Bound {
    listener: Listener,
    endpoint: Endpoint,
    endpoint_file: PathBuf,
    api: Arc<Api>,
    claim: Claim,
}

// Create the endpoint; the caller already holds the lock.
pub fn bind(api: Arc<Api>, db: &Path, endpoint: Endpoint, claim: Claim) -> Result<Bound> {
    // A killed server leaves its socket behind; nobody listening on it means the name is free.
    let listener = match transport::bind(&endpoint) {
        Ok(listener) => listener,
        Err(_) if transport::connect(&endpoint).is_err() => {
            transport::unlink(&endpoint);
            transport::bind(&endpoint).with_context(|| format!("cannot listen on {endpoint:?}"))?
        }
        Err(e) => return Err(e).with_context(|| format!("cannot listen on {endpoint:?}")),
    };
    transport::set_private(&endpoint);
    let endpoint_file = Endpoint::file_path(db);
    endpoint::write(&endpoint_file, &endpoint)
        .with_context(|| format!("cannot write {}", endpoint_file.display()))?;
    println!("mypi: listening on {endpoint:?}");
    Ok(Bound {
        listener,
        endpoint,
        endpoint_file,
        api,
        claim,
    })
}

// Serve until the api says every front end is gone.
pub fn serve(bound: Bound) -> Result<()> {
    let Bound {
        listener,
        endpoint,
        endpoint_file,
        api,
        claim: _claim,
    } = bound;
    let stopping = Arc::new(AtomicBool::new(false));

    {
        let api = Arc::clone(&api);
        let stopping = Arc::clone(&stopping);
        std::thread::Builder::new()
            .name("ipc-accept".to_string())
            .spawn(move || stream::serve_loop("ipc", listener, api, stopping))
            .context("cannot start the accept loop")?;
    }

    // A front end starts a server and then reaches for its socket: the idle clock may not start before it arrives, or the server would take the socket away from under it.
    let started = Instant::now();
    while api.live() == 0 && started.elapsed() < BOOT {
        std::thread::sleep(Duration::from_millis(50));
    }

    while !api.idle_for(GRACE) {
        std::thread::sleep(Duration::from_millis(250));
    }
    stopping.store(true, Ordering::Release);
    transport::unlink(&endpoint);
    endpoint::remove(&endpoint_file);
    api.shutdown()?;
    Ok(())
}

// `--server` in one step: claim, bind, serve.
pub fn run(api: Api, db: &Path, endpoint: Endpoint, claim: Claim) -> Result<()> {
    serve(bind(Arc::new(api), db, endpoint, claim)?)
}

impl stream::Handler for Api {
    type Conn = Conn;

    fn connect(&self) -> (Conn, Receiver<Outgoing>) {
        Api::connect(self)
    }

    fn receive(&self, conn: &Conn, frame: Frame) -> Option<Outgoing> {
        Api::receive(self, conn, frame)
    }

    fn send(&self, conn: &Conn, out: Outgoing) -> bool {
        conn.send(out)
    }

    fn disconnect(&self, conn: &Conn) {
        Api::disconnect(self, conn);
    }
}
