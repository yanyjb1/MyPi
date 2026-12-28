// ACP client mode entry: spawns the external ACP agent and serves MyPi's local IPC protocol.

mod events;
mod host;
mod rpc;
mod state;
mod translate;

use std::io::{BufReader, BufWriter};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::{Context, Result};

use crate::ipc::contract::Frame;
use crate::ipc::endpoint::{self, Endpoint, Kind};
use crate::ipc::line::{self, Lines};
use crate::ipc::stream;
use crate::ipc::transport::{self, Listener, Stream};
use crate::server::config::Config;

use translate::AcpBridge;

// Running ACP bridge server; dropping it unlinks the temporary endpoint and stops the agent.
pub struct AcpServer {
    endpoint: Endpoint,
    stopping: Arc<AtomicBool>,
    bridge: Arc<AcpBridge>,
}

impl AcpServer {
    pub fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    pub fn protocol_version(&self) -> crate::acp::schema::ProtocolVersion {
        self.bridge.version
    }

    pub fn shutdown(&self) {
        self.stopping.store(true, Ordering::Release);
        transport::unlink(&self.endpoint);
        self.bridge.shutdown();
    }
}

impl Drop for AcpServer {
    fn drop(&mut self) {
        self.shutdown();
    }
}

// Start an in-process ACP-to-MyPi IPC server on an ephemeral local endpoint.
pub fn start(command: &str, cwd: &Path, cfg: Config, kind: Kind) -> Result<AcpServer> {
    let bridge = AcpBridge::spawn(command, cwd, cfg)?;
    let ep = ephemeral_endpoint(kind);
    let listener = transport::bind(&ep)
        .with_context(|| format!("cannot bind ACP bridge endpoint {ep:?}"))?;
    set_private(&ep);

    let stopping = Arc::new(AtomicBool::new(false));
    let accept_bridge = Arc::clone(&bridge);
    let accept_stop = Arc::clone(&stopping);
    std::thread::Builder::new()
        .name("acp-ipc-accept".to_string())
        .spawn(move || accept_loop(listener, accept_bridge, accept_stop))
        .context("cannot start ACP IPC accept loop")?;

    Ok(AcpServer {
        endpoint: ep,
        stopping,
        bridge,
    })
}

fn ephemeral_endpoint(kind: Kind) -> Endpoint {
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    match kind {
        Kind::Unix => Endpoint::Unix {
            path: endpoint::runtime_dir().join(format!("mypi-acp-{pid}-{nanos:x}.sock")),
        },
        Kind::Pipe => Endpoint::Pipe {
            name: format!(r"\\.\pipe\mypi-acp-{pid}-{nanos:x}"),
        },
    }
}

fn accept_loop(listener: Listener, bridge: Arc<AcpBridge>, stopping: Arc<AtomicBool>) {
    let mut next = 0u64;
    loop {
        if stopping.load(Ordering::Acquire) {
            return;
        }
        let Ok(stream) = listener.accept() else {
            return;
        };
        if stopping.load(Ordering::Acquire) {
            return;
        }
        next += 1;
        let b = Arc::clone(&bridge);
        let _ = std::thread::Builder::new()
            .name(format!("acp-ipc-conn-{next}"))
            .spawn(move || handle_conn(stream, b, next));
    }
}

fn handle_conn(stream: Stream, bridge: Arc<AcpBridge>, id: u64) {
    let (conn_id, queue) = bridge.connect();
    let _guard = DisconnectGuard {
        bridge: &bridge,
        conn_id,
    };
    let out = BufWriter::new(stream.clone());
    if std::thread::Builder::new()
        .name(format!("acp-ipc-write-{id}"))
        .spawn(move || stream::write(out, queue))
        .is_err()
    {
        return;
    }

    let mut lines = Lines::new(BufReader::new(stream));
    loop {
        let Ok(Some(raw)) = lines.next_line() else {
            break;
        };
        let Ok(frame) = line::decode::<Frame>(raw) else {
            break;
        };
        if let Some(reply) = bridge.receive(conn_id, frame)
            && let Some(tx) = bridge.conn_sender(conn_id)
            && tx.send(Arc::new(reply)).is_err()
        {
            break;
        }
    }
}

struct DisconnectGuard<'a> {
    bridge: &'a AcpBridge,
    conn_id: u64,
}

impl Drop for DisconnectGuard<'_> {
    fn drop(&mut self) {
        self.bridge.disconnect(self.conn_id);
    }
}

fn set_private(endpoint: &Endpoint) {
    #[cfg(unix)]
    if let Endpoint::Unix { path } = endpoint {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    #[cfg(windows)]
    let _ = endpoint;
}
