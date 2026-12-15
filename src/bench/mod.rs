// Built-in performance benchmark suite (`mypi --bench [--quick]`).

mod driver;
mod gateway;
mod metrics;
mod run;
mod worker;

pub use run::run;
pub use worker::{WORKER_ENV, run_worker};
