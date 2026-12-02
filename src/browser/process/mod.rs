// One browser process: the port it listens on, and how it is taken down with the server.

mod browser;
mod launch;
mod port;
mod profile;

pub(crate) use browser::Browser;
pub(super) use launch::launch;
pub(crate) use profile::profile_dir;
