// Multi-process TUI benchmark suite: isolated server, headless pty driver, and per-session workers.

mod driver;
mod env;
mod fixtures;
mod run;
mod sink;
mod typer;
mod worker;

pub(crate) use run::run;
pub(crate) use worker::run_worker;
