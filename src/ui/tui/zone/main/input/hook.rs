// Answers a turn of the busy/focus pair with a one-shot shell command, configured by hook.json.

use std::path::PathBuf;

use serde_json::Value;

use crate::platform::env;
use crate::platform::proc::{Origin, Process};
use crate::platform::shell::Shell;

// The marker that turns a directory into a project; its hook.json overrides the global one.
const PROJECT_MARKER: &str = ".mypi";

// The four turns a hook may answer: one axis flips, the other is read as the condition.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    Busy,
    Idle,
    Blur,
    Focus,
}

// Every turn with its hook.json key.
const TURNS: [(&str, Turn); 4] = [
    ("busy", Turn::Busy),
    ("idle", Turn::Idle),
    ("blur", Turn::Blur),
    ("focus", Turn::Focus),
];

// Whether a named state holds against the pair: the condition a hook names.
fn holds(state: &str, busy: bool, focused: bool) -> bool {
    match state {
        "busy" => busy,
        "idle" => !busy,
        "focused" => focused,
        "unfocused" => !focused,
        _ => false,
    }
}

// One loaded rule: which turn it answers, the optional condition, and the command.
struct Rule {
    turn: Turn,
    when: Option<String>,
    run: String,
}

// The hook tables and the last pair seen: a turn is a change in that pair, never a repeated frame.
pub(super) struct Hook {
    rules: Vec<Rule>,
    last_busy: bool,
    last_focused: bool,
}

impl Hook {
    pub(super) fn new() -> Hook {
        Hook {
            rules: load(),
            last_busy: false,
            last_focused: true,
        }
    }

    // The pair moved: run every rule whose turn just happened and whose condition holds.
    pub(super) fn observe(&mut self, busy: bool, focused: bool, session: Option<&str>) {
        let (was_busy, was_focused) = (self.last_busy, self.last_focused);
        self.last_busy = busy;
        self.last_focused = focused;
        let turned = [
            (busy && !was_busy).then_some(Turn::Busy),
            (!busy && was_busy).then_some(Turn::Idle),
            (!focused && was_focused).then_some(Turn::Blur),
            (focused && !was_focused).then_some(Turn::Focus),
        ];
        for rule in &self.rules {
            let due = turned.contains(&Some(rule.turn));
            let passes = rule
                .when
                .as_deref()
                .map_or(true, |state| holds(state, busy, focused));
            if due && passes {
                run(&rule.run, session);
            }
        }
    }
}

// Read the global hook.json then the project one in one synchronous startup pass; a project key overrides the global of the same turn.
fn load() -> Vec<Rule> {
    let mut roots: Vec<PathBuf> = vec![env::config_dir()];
    if let Ok(cwd) = std::env::current_dir() {
        let project = cwd.join(PROJECT_MARKER);
        if project.is_dir() {
            roots.push(project);
        }
    }
    let mut rules: Vec<Rule> = Vec::new();
    for root in roots {
        let Ok(text) = std::fs::read_to_string(root.join("hook.json")) else {
            continue;
        };
        let Ok(Value::Object(map)) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        for (key, turn) in TURNS {
            let Some(spec) = map.get(key).and_then(Value::as_object) else {
                continue;
            };
            let Some(run) = spec.get("run").and_then(Value::as_str) else {
                continue;
            };
            let rule = Rule {
                turn,
                when: spec.get("when").and_then(Value::as_str).map(str::to_string),
                run: run.to_string(),
            };
            match rules.iter_mut().find(|seen| seen.turn == turn) {
                Some(slot) => *slot = rule,
                None => rules.push(rule),
            }
        }
    }
    rules
}

// One-shot spawn: blocks this thread only while the fork thread creates the child, then the shell runs detached and the platform reaps its tree.
fn run(line: &str, session: Option<&str>) {
    let Ok(shell) = Shell::detect() else {
        return;
    };
    let mut cmd = shell.command(line);
    cmd.env("MYPI_SESSION", session.unwrap_or("MyPi"));
    let _ = Process::spawn_detached(Origin::Frontend, &mut cmd);
}
