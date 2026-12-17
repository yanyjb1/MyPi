// Experiment definition input: YAML schema, static validation, and matrix expansion.

mod matrix;
mod schema;

pub(crate) use schema::{BranchSpec, Experiment, NarrateRule, ProbeSpec, RoleSpec, load};
