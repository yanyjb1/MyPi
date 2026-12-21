// Built-in performance benchmark suite (`mypi --bench [tui|orch] [--rate N]`).

mod gateway;
mod metrics;
mod orchestra;
mod run;
mod tui;

pub use run::run;
