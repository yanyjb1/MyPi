// Finding a free debugging port, and checking that one answers.

use std::time::Duration;

// A port nothing holds yet, so the launch argv can name it instead of being told it afterwards.
pub(super) fn free_port() -> anyhow::Result<u16> {
    let held = std::net::TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| anyhow::anyhow!("finding a free debugging port: {e}"))?;
    let port = held.local_addr()?.port();
    drop(held);
    Ok(port)
}

// True when something accepts TCP on 127.0.0.1:port.
pub(crate) fn port_alive(port: u16) -> bool {
    std::net::TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], port)),
        Duration::from_millis(400),
    )
    .is_ok()
}
