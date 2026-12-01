// Which protocol the browser on a port speaks, decided by asking it for the tab list we would ask for anyway.

use super::{Kernel, Seat, bidi, cdp};

// The BiDi session is asked first: Chromium has no `/session` to upgrade, so it cannot answer for Firefox, while Firefox may answer the DevTools list as well.
pub(crate) fn seat(port: u16) -> anyhow::Result<Seat> {
    let bidi = bidi::tabs(port);
    if bidi.is_ok() {
        return Ok(Seat {
            kernel: Kernel::Bidi,
            port,
        });
    }
    match cdp::tabs(port) {
        Ok(_) => Ok(Seat {
            kernel: Kernel::Cdp,
            port,
        }),
        Err(devtools) => {
            let bidi = bidi.err().map(|e| e.to_string()).unwrap_or_default();
            anyhow::bail!(
                "the browser on 127.0.0.1:{port} answers neither protocol (bidi: {bidi}; devtools: {devtools})"
            )
        }
    }
}
