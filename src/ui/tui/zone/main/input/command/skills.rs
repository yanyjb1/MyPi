// `/skills` — enable a skill by its scoped name, its body leading the message.

use super::meta::{Arg, CommandMeta};

use super::{Call, Done};

pub const META: CommandMeta = CommandMeta {
    name: "/skills",
    aliases: &[],
    args: &[Arg::Skill, Arg::Text],
    detail: "cmd_skills",
    run,
};

pub fn run(call: &mut Call<'_>) -> Done {
    let rest = call.args.trim();
    if rest.is_empty() {
        return Done::Hold;
    }
    let (name, message) = match rest.split_once(char::is_whitespace) {
        Some((name, message)) => (name, message.trim()),
        None => (rest, ""),
    };
    if message.is_empty() {
        return Done::Hold;
    }
    // The server resolves the name and puts the body in front: no skill folder is read here.
    Done::Submit {
        prefix: None,
        skill: Some(name.to_string()),
        text: message.to_string(),
    }
}
