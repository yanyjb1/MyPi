// One browser process: the port it listens on, and how it is taken down with the server.

mod launch;

use std::path::PathBuf;

use super::driver::Seat;
use crate::platform::proc::Process;
use crate::server::config::BrowserOptions;

pub(crate) fn profile_dir(cfg: &BrowserOptions) -> PathBuf {
    cfg.profile_dir.clone().unwrap_or_else(|| {
        crate::platform::env::data_dir()
            .join("browser")
            .join("profile")
    })
}

// A port nothing holds yet, so the launch argv can name it instead of being told it afterwards.
fn free_port() -> anyhow::Result<u16> {
    let held = std::net::TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| anyhow::anyhow!("finding a free debugging port: {e}"))?;
    let port = held.local_addr()?.port();
    drop(held);
    Ok(port)
}

// A browser: one this process launched, which it also closes.
pub(crate) struct Browser {
    process: Option<Process>,
    seat: Seat,
}

// A launch, from argv to a browser that answers one of the two protocols.
pub(crate) fn launch(cfg: &BrowserOptions, profile: &std::path::Path) -> anyhow::Result<Browser> {
    launch::launch(cfg, profile)
}

impl Browser {
    // A browser whose port and protocol a launch already answered.
    pub(crate) fn new(process: Process, seat: Seat) -> Browser {
        Browser {
            process: Some(process),
            seat,
        }
    }

    pub(crate) fn seat(&self) -> Seat {
        self.seat
    }

    // True while the port still answers and the process has not exited.
    pub(crate) fn alive(&mut self) -> bool {
        match self.process.as_ref().map(Process::try_wait) {
            Some(Ok(None)) => port_alive(self.seat.port),
            _ => false,
        }
    }

    pub(crate) fn stop(&mut self) {
        if let Some(process) = self.process.as_ref() {
            process.stop();
            let _ = process.wait_timeout(std::time::Duration::from_millis(50));
        }
        self.process = None;
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.stop();
    }
}

// True when something accepts TCP on 127.0.0.1:port.
pub(crate) fn port_alive(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        std::time::Duration::from_millis(400),
    )
    .is_ok()
}
