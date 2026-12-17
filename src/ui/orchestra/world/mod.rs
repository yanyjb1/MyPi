// Pure simulation core: roles, circles, inboxes, narrator rules, and reply parsing.

mod narrate;
mod state;
mod syntax;

pub(crate) use narrate::Narrator;
pub(crate) use state::World;
pub(crate) use syntax::{Line, Reply, parse_reply};
