// The shell family: the command tool, its aliases, and the rule engine that judges a command line.

pub(crate) mod admit;
pub(crate) mod alias;
pub(crate) mod atoms;
pub(crate) mod cwd;
pub(crate) mod guard;
pub(crate) mod pattern;
pub(crate) mod policy;
pub(crate) mod primitives;
pub(crate) mod rules;
pub(crate) mod runner;
pub(crate) mod segment;
pub(crate) mod tool;
