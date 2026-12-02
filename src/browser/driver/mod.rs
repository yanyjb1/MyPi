// One browser on its debugging port, whichever protocol it answers, and the tabs it holds.

pub(crate) mod bidi;
pub(crate) mod cdp;
pub(crate) mod input;
mod kernel;
mod probe;
mod script;
mod view;
mod wire;

pub(crate) use kernel::{Kernel, Seat};
pub(crate) use script::{clusters, quoted};
pub(crate) use view::{ACTION_TIMEOUT, Clip, Key, Tab, View, World};
pub(crate) use wire::Knocker;
