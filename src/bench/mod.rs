// Built-in performance benchmark suite (`mypi --bench [tui|orch] [--rate N]`).

mod driver;
mod gateway;
mod metrics;
mod orchestra;
mod run;
mod worker;

pub use run::{Mode, run};
pub use worker::{WORKER_ENV, run_worker};
