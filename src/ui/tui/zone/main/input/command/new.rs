// `/new` — a fresh conversation, without attaching another.

use super::meta::CommandMeta;
use crate::ui::tui::zone::main::input::ExitRequest;

use super::{Call, Done};

pub const META: CommandMeta = CommandMeta {
    name: "/new",
    aliases: &[],
    args: &[],
    detail: "cmd_new",
    run,
};

pub fn run(_call: &mut Call<'_>) -> Done {
    Done::Exit(ExitRequest::New)
}
