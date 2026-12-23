// Experiment definition input: YAML schema, static validation, and matrix expansion.

mod matrix;
mod roles;
mod schema;

pub(crate) use schema::{
    BranchSpec, Experiment, ProbeSpec, ProbeWhen, RoleSpec, load, strip_spec_suffix,
};
