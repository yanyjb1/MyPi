// ACP client bridge server: spawns the external ACP agent and serves MyPi's local IPC protocol.

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;

use anyhow::{Context, Result};

use crate::ipc::contract::{Frame, Outgoing};
use crate::ipc::endpoint::{self, Endpoint, Kind};
use crate::ipc::stream;
use crate::ipc::transport;
use crate::server::config::Config;

use super::translate::AcpBridge;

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
    let listener =
        transport::bind(&ep).with_context(|| format!("cannot bind ACP bridge endpoint {ep:?}"))?;
    transport::set_private(&ep);

    let stopping = Arc::new(AtomicBool::new(false));
    let accept_bridge = Arc::new(BridgeHandler(Arc::clone(&bridge)));
    let accept_stop = Arc::clone(&stopping);
    std::thread::Builder::new()
        .name("acp-ipc-accept".to_string())
        .spawn(move || stream::serve_loop("acp-ipc", listener, accept_bridge, accept_stop))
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

struct BridgeHandler(Arc<AcpBridge>);

impl stream::Handler for BridgeHandler {
    type Conn = u64;

    fn connect(&self) -> (u64, Receiver<Outgoing>) {
        self.0.connect()
    }

    fn receive(&self, conn: &u64, frame: Frame) -> Option<Outgoing> {
        self.0.receive(*conn, frame).map(Outgoing::frame)
    }

    fn send(&self, conn: &u64, out: Outgoing) -> bool {
        self.0
            .conn_sender(*conn)
            .is_some_and(|tx| tx.send(out).is_ok())
    }

    fn disconnect(&self, conn: &u64) {
        self.0.disconnect(*conn);
    }
}
