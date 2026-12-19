// Batch-end static check, targeted test execution, fault placement, and git commit.

mod commit;
mod fault;

pub(crate) use fault::{Audit, Slot, push_shell, settle, unparsed};
