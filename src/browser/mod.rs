// The browser domain: what a call may do, and the browser it does it through.

mod args;
mod artifact;
mod driver;
mod halt;
mod html;
pub mod lifecycle;
mod ops;
mod page;
mod process;
mod run;
mod search;
mod seen;
mod tabs;
mod url;
mod verify;

pub use args::WebArgs;
pub use lifecycle::{Setup, shutdown};
pub use run::run;
pub(crate) use search::ENGINES;

// A session's end also takes what its reads had shown the model.
pub fn close_session(session: i64) {
    tabs::close_session(session);
    seen::forget(session);
}
