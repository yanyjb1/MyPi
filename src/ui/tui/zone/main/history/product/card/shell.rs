// shell: the command, then its output.

use super::super::super::row::Row;
use super::frame::wrap_rows;
use super::{ToolBlock, ToolRenderer, command_rows};

pub(crate) struct Shell;

impl ToolRenderer for Shell {
    fn call_body(&self, b: &ToolBlock<'_>) -> Vec<Row> {
        let cmd = b.args.text("command").unwrap_or_default();
        wrap_rows(command_rows(&cmd, &b.spans(), true), b.inner_width())
    }
}
