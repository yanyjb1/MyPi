// The slash command table, lookups, completion trigger check, and built-in command handlers.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::meta::{self, Arg, Call, CommandMeta, Done, Write};
use crate::ui::tui::zone::Frame;
use crate::ui::tui::zone::main::desk::{Effect, Hire, MemoAsk, MemoScope};
use crate::ui::tui::zone::main::input::{ExitRequest, Notice};

const fn cmd(
    name: &'static str,
    aliases: &'static [&'static str],
    args: &'static [Arg],
    detail: &'static str,
    run: fn(&mut Call<'_>) -> Done,
) -> CommandMeta {
    CommandMeta {
        name,
        aliases,
        args,
        detail,
        run,
    }
}

pub const TABLE: &[CommandMeta] = &[
    cmd("/name", &[], &[Arg::Text], "cmd_name", run_name),
    cmd("/cdp", &[], &[Arg::Path], "cmd_cdp", run_cdp),
    cmd(
        "/compact",
        &[],
        &[Arg::Number, Arg::Text],
        "cmd_compact",
        run_compact,
    ),
    cmd("/switch", &[], &[Arg::Model], "cmd_switch", run_switch),
    cmd("/effort", &[], &[Arg::Effort], "cmd_effort", run_effort),
    cmd("/model", &[], &[Arg::Model], "cmd_model", run_model),
    cmd("/profile", &[], &[Arg::Profile], "cmd_profile", run_profile),
    cmd("/usage", &[], &[], "cmd_usage", run_usage),
    cmd("/memo", &[], &[Arg::Text], "cmd_memo", run_memo),
    cmd("/prepare", &[], &[Arg::Text], "cmd_prepare", run_prepare),
    cmd("/resume", &[], &[], "cmd_resume", |_| {
        Done::Exit(ExitRequest::OpenResume)
    }),
    cmd("/hub", &[], &[], "cmd_hub", |_| {
        Done::Exit(ExitRequest::OpenHub)
    }),
    #[cfg(feature = "figures_in_tui")]
    cmd("/figures", &[], &[], "cmd_figures", |_| {
        Done::Exit(ExitRequest::OpenFigures)
    }),
    cmd("/new", &[], &[], "cmd_new", |_| {
        Done::Exit(ExitRequest::New)
    }),
    cmd("/q", &["/quit", "/exit"], &[], "cmd_quit", |_| {
        Done::Exit(ExitRequest::Quit)
    }),
    cmd(
        "/skills",
        &[],
        &[Arg::Skill, Arg::Text],
        "cmd_skills",
        run_skills,
    ),
];

const _: () = assert!(meta::valid(TABLE));

pub fn split(input: &str) -> Option<(&'static CommandMeta, &str)> {
    meta::split(TABLE, input)
}

pub fn lookup(name: &str) -> Option<&'static CommandMeta> {
    meta::lookup(TABLE, name)
}

// Allocation-free check on `&[char]` for ordinary drafts; only builds a short string for single-line slash commands.
pub fn wants_chars(chars: &[char], cursor: usize) -> bool {
    let cursor = cursor.min(chars.len());
    let before = &chars[..cursor];
    if before.first() == Some(&'/') && !before.contains(&'\n') {
        let before_str: String = before.iter().collect();
        return match slot(&before_str) {
            None => true,
            Some(arg) => matches!(
                arg,
                Some(Arg::Path | Arg::Model | Arg::Profile | Arg::Effort | Arg::Skill)
            ),
        };
    }
    let mut start = cursor;
    while start > 0 && !chars[start - 1].is_whitespace() {
        start -= 1;
    }
    let word = &chars[start..cursor];
    word.len() > 1 && word.contains(&'/')
}

pub fn slot(before: &str) -> Option<Option<Arg>> {
    let index = meta::word_index(before);
    if index == 0 {
        return None;
    }
    let name = before.split_whitespace().next()?;
    Some(lookup(name)?.arg(index - 1))
}

fn meta_post(name: &str, content: Value) -> Frame {
    Frame::new("post", "meta", json!({"name": name, "content": content}))
}

fn pair(args: &str) -> Option<(String, String)> {
    let (provider, model) = args.split_once(':')?;
    let (provider, model) = (provider.trim(), model.trim());
    if provider.is_empty() || model.is_empty() {
        return None;
    }
    Some((provider.to_string(), model.to_string()))
}

fn split_head(text: &str) -> (&str, &str) {
    match text.split_once(char::is_whitespace) {
        Some((head, rest)) => (head, rest.trim_start()),
        None => (text, ""),
    }
}

fn run_name(call: &mut Call<'_>) -> Done {
    let name = (!call.args.is_empty()).then(|| call.args.to_string());
    let notice = Notice::Named(name.clone());
    let Some(session) = call.session else {
        call.data.name = name;
        return Done::Notice(notice);
    };
    Done::Write(Write {
        letter: meta_post("name", json!({"session": session, "name": name})),
        effect: Some(Effect::Rename(name)),
        notice,
    })
}

fn run_cdp(call: &mut Call<'_>) -> Done {
    if call.args.is_empty() {
        return Done::Hold;
    }
    let Some(target) = resolve_dir(Path::new(&call.data.cwd), &call.data.home, call.args) else {
        return Done::Notice(Notice::NoDir(call.args.to_string()));
    };
    let path = target.to_string_lossy();
    let notice = Notice::Cwd(crate::ui::tui::text::short(&path));
    let Some(session) = call.session else {
        call.data.cwd = path.into_owned();
        call.data.picked = true;
        return Done::Notice(notice);
    };
    let letter = meta_post("cwd", json!({"session": session, "path": path}));
    Done::Write(Write::new(letter, notice))
}

fn resolve_dir(cwd: &Path, home: &str, raw: &str) -> Option<PathBuf> {
    let raw = raw.trim();
    if raw.is_empty() {
        return None;
    }
    let given = match raw.strip_prefix('~') {
        Some(rest) if rest.is_empty() || rest.starts_with(['/', '\\']) => {
            let home = Path::new(home);
            let rest = rest.trim_start_matches(['/', '\\']);
            if rest.is_empty() {
                home.to_path_buf()
            } else {
                home.join(rest)
            }
        }
        Some(_) => return None,
        None => PathBuf::from(raw),
    };
    let given = if given.is_absolute() {
        given
    } else {
        cwd.join(given)
    };
    let real = crate::platform::env::canonicalize(&given).ok()?;
    real.is_dir().then_some(real)
}

fn run_compact(call: &mut Call<'_>) -> Done {
    let Some(session) = call.session else {
        return Done::Notice(Notice::NothingToCompact);
    };
    let (head, rest) = split_head(call.args);
    let keep = if let Some(n) = head
        .strip_suffix(['k', 'K'])
        .and_then(|s| s.parse::<u64>().ok())
    {
        Some((Some(n.saturating_mul(1000)), None))
    } else {
        head.parse::<u64>().ok().map(|n| (None, Some(n)))
    };
    let (chars, blocks, focus_raw) = match keep {
        Some((c, b)) => (c, b, rest.trim()),
        None => (None, None, call.args),
    };
    let focus = (!focus_raw.is_empty()).then(|| focus_raw.to_string());
    let mut content = json!({"session": session, "focus": focus});
    if let Some(n) = chars {
        content["retention"] = json!({"chars": n});
    } else if let Some(n) = blocks {
        content["retention"] = json!({"blocks": n});
    }
    Done::Write(Write::new(
        Frame::new("subscribe", "compact", content),
        Notice::Compacted {
            chars,
            blocks,
            focus,
        },
    ))
}

fn run_switch(call: &mut Call<'_>) -> Done {
    let Some((provider, model)) = pair(call.args) else {
        return Done::Hold;
    };
    let address = format!("{provider}:{model}");
    let notice = Notice::Switched(address.clone());
    let Some(session) = call.session else {
        call.data.address = Some(address);
        return Done::Notice(notice);
    };
    Done::Write(Write {
        letter: meta_post(
            "switch",
            json!({"session": session, "model": {"provider": provider, "model": model}}),
        ),
        effect: Some(Effect::Switch(address)),
        notice,
    })
}

fn run_effort(call: &mut Call<'_>) -> Done {
    if call.data.efforts.is_empty() {
        return Done::Notice(Notice::NoEffort);
    }
    let rung = call.args.trim().to_ascii_lowercase();
    if rung.is_empty() {
        return Done::Hold;
    }
    if rung != "auto" && !call.data.efforts.iter().any(|d| d == &rung) {
        return Done::Notice(Notice::NotDeclared(rung));
    }
    let notice = Notice::Effort(rung.clone());
    let Some(session) = call.session else {
        call.data.effort = rung;
        return Done::Notice(notice);
    };
    Done::Write(Write {
        letter: meta_post("effort", json!({"session": session, "effort": rung})),
        effect: Some(Effect::Effort(rung)),
        notice,
    })
}

fn run_model(call: &mut Call<'_>) -> Done {
    let Some((provider, model)) = pair(call.args) else {
        return Done::Hold;
    };
    let address = format!("{provider}:{model}");
    call.data.address = Some(address.clone());
    let letter = Frame::new(
        "post",
        "default_model",
        json!({"model": {"provider": provider, "model": model}}),
    );
    Done::Write(Write::new(letter, Notice::Default(address)))
}

fn run_profile(call: &mut Call<'_>) -> Done {
    if call.session.is_some() {
        return Done::Notice(Notice::ProfileAfterStart);
    }
    let name = (!call.args.is_empty()).then(|| call.args.to_string());
    call.data.profile = name.clone();
    Done::Notice(Notice::Profile(name))
}

fn run_usage(call: &mut Call<'_>) -> Done {
    if call.session.is_none() {
        return Done::Notice(Notice::NoSession);
    }
    Done::Hire(Hire::Usage)
}

fn run_skills(call: &mut Call<'_>) -> Done {
    let rest = call.args.trim();
    if rest.is_empty() {
        return Done::Hold;
    }
    let (name, message) = split_head(rest);
    let message = message.trim();
    if message.is_empty() {
        return Done::Hold;
    }
    Done::Submit {
        prefix: None,
        skill: Some(name.to_string()),
        text: message.to_string(),
        prepare: false,
    }
}

// A message whose lead is the workspace's own: `/prepare`, with or without words of its own.
fn run_prepare(call: &mut Call<'_>) -> Done {
    Done::Submit {
        prefix: None,
        skill: None,
        text: call.args.trim().to_string(),
        prepare: true,
    }
}

fn run_memo(call: &mut Call<'_>) -> Done {
    let rest = call.args.trim();
    if rest.is_empty() {
        return Done::Hire(Hire::Memo(MemoAsk::List));
    }
    let (op, rest) = split_head(rest);
    let (scope, after_scope) = match split_head(rest) {
        ("current", tail) => (MemoScope::Current, tail),
        ("global", tail) => (MemoScope::Global, tail),
        _ => (MemoScope::Global, rest),
    };
    let ask = match op {
        "list" => MemoAsk::List,
        "history" | "del" => {
            let (name, _) = split_head(after_scope);
            if name.is_empty() {
                return Done::Hold;
            }
            let name = name.to_string();
            if op == "history" {
                MemoAsk::History { scope, name }
            } else {
                MemoAsk::Del { scope, name }
            }
        }
        "add" | "mod" => {
            let (name, content) = split_head(after_scope);
            let content = content.trim();
            if name.is_empty() || content.is_empty() {
                return Done::Hold;
            }
            let (name, content) = (name.to_string(), content.to_string());
            if op == "add" {
                MemoAsk::Add {
                    scope,
                    name,
                    content,
                }
            } else {
                MemoAsk::Mod {
                    scope,
                    name,
                    content,
                }
            }
        }
        _ => return Done::Notice(Notice::MemoUsage),
    };
    Done::Hire(Hire::Memo(ask))
}
