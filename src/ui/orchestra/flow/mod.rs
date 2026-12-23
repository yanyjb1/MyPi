// Judge-call handling: parse one raw call, advance it to its result, and the pause outcomes.

mod call;
mod pause;
mod step;

pub(crate) use call::{ParsedCall, build_wake_turns, parse_call};
pub(crate) use pause::{
    BranchOutcome, PauseDetail, PauseReport, pause_on_inference_exhausted, pause_on_judge_error,
    undelivered_label,
};
pub(crate) use step::{StepControl, execute_pending_call};
