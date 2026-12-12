// `/q` — leave.

use super::meta::CommandMeta;
use crate::ui::tui::zone::main::input::ExitRequest;

use super::{Call, Done};

pub const META: CommandMeta = CommandMeta {
    name: "/q",
    aliases: &["/quit", "/exit"],
    args: &[],
    detail: "cmd_quit",
    run,
};

pub fn run(_call: &mut Call<'_>) -> Done {
    Done::Exit(ExitRequest::Quit)
}
