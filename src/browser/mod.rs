// The browser domain: what a call may do, and the browser it does it through.

mod args;
mod artifact;
mod driver;
mod halt;
mod html;
pub mod lifecycle;
mod ops;
mod options;
mod page;
mod process;
mod run;
mod seen;
mod session;
mod tabs;
mod url;

pub use args::WebArgs;
pub use lifecycle::{Setup, shutdown};
pub use options::BrowserOptions;
pub use run::run;
pub use session::close_session;
