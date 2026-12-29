// Platform dispatch for cross-process endpoints: bind, connect, unlink, and socket permissions.

use std::io;

use crate::ipc::endpoint::Endpoint;

#[cfg(unix)]
use super::unix;
#[cfg(windows)]
use super::windows;
use super::{Listener, Stream};

pub fn bind(endpoint: &Endpoint) -> io::Result<Listener> {
    match endpoint {
        #[cfg(unix)]
        Endpoint::Unix { path } => unix::bind(path),
        #[cfg(windows)]
        Endpoint::Pipe { name } => windows::bind(name),
        #[cfg(unix)]
        Endpoint::Pipe { .. } => unsupported(endpoint),
        #[cfg(windows)]
        Endpoint::Unix { .. } => unsupported(endpoint),
    }
}

pub fn connect(endpoint: &Endpoint) -> io::Result<Stream> {
    match endpoint {
        #[cfg(unix)]
        Endpoint::Unix { path } => unix::connect(path),
        #[cfg(windows)]
        Endpoint::Pipe { name } => windows::connect(name),
        #[cfg(unix)]
        Endpoint::Pipe { .. } => unsupported(endpoint),
        #[cfg(windows)]
        Endpoint::Unix { .. } => unsupported(endpoint),
    }
}

#[cfg(unix)]
pub fn unlink(endpoint: &Endpoint) {
    if let Endpoint::Unix { path } = endpoint {
        unix::unlink(path);
    }
}

// A pipe name goes away when the last handle closes, so there is nothing to remove.
#[cfg(windows)]
pub fn unlink(_: &Endpoint) {}

// Restrict a Unix domain socket to the current user (0600); no-op on Windows.
pub fn set_private(endpoint: &Endpoint) {
    #[cfg(unix)]
    if let Endpoint::Unix { path } = endpoint {
        use std::os::unix::fs::PermissionsExt;
        if let Err(e) = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600)) {
            eprintln!("mypi: cannot set 0600 on {}: {e}", path.display());
        }
    }
    #[cfg(windows)]
    let _ = endpoint;
}

fn unsupported<T>(endpoint: &Endpoint) -> io::Result<T> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        format!("{endpoint:?} is not written on this platform"),
    ))
}
