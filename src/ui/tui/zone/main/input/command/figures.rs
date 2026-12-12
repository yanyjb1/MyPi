// `/figures` — this conversation's pictures, full screen.

use super::meta::CommandMeta;
use crate::ui::tui::zone::main::input::ExitRequest;

use super::{Call, Done};

pub const META: CommandMeta = CommandMeta {
    name: "/figures",
    aliases: &[],
    args: &[],
    detail: "cmd_figures",
    run,
};

pub fn run(_call: &mut Call<'_>) -> Done {
    Done::Exit(ExitRequest::OpenFigures)
}
