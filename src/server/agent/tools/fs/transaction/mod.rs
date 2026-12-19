// The batch's file transaction: snapshot, macro expansion, patch translation, overlap/syntax gating, and atomic landing.

mod build;
pub(crate) mod edit;
mod expand;
mod judge;
mod plan;

pub(crate) use super::receipt::run;
pub(crate) use build::prepare;
pub(crate) use plan::{
    Asked, Change, Foreign, Kind, Landed, Plan, Slice, drain, real, reason, snapshot,
};
