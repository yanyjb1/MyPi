// Answers a turn of the busy/focus pair with a one-shot shell command, configured by hook.json.

use serde_json::Value;

use crate::platform::env;
use crate::platform::proc::{Origin, Process};
use crate::platform::shell::Shell;
use crate::ui::tui::zone::main::val::Val;

const PROJECT_MARKER: &str = ".mypi";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Turn {
    Busy,
    Idle,
    Blur,
    Focus,
}

const TURNS: [(&str, Turn); 4] = [
    ("busy", Turn::Busy),
    ("idle", Turn::Idle),
    ("blur", Turn::Blur),
    ("focus", Turn::Focus),
];

fn holds(state: &str, busy: bool, focused: bool) -> bool {
    match state {
        "busy" => busy,
        "idle" => !busy,
        "focused" => focused,
        "unfocused" => !focused,
        _ => false,
    }
}

struct Rule {
    turn: Turn,
    when: Option<String>,
    run: String,
}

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
                .is_none_or(|state| holds(state, busy, focused));
            if due && passes {
                run(&rule.run, session);
            }
        }
    }
}

fn load() -> Vec<Rule> {
    let mut roots = vec![env::config_dir()];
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
        let Ok(value) = serde_json::from_str::<Value>(&text) else {
            continue;
        };
        for (key, turn) in TURNS {
            let Some(spec) = value.get(key) else {
                continue;
            };
            let Some(run) = spec.opt_str("run") else {
                continue;
            };
            let rule = Rule {
                turn,
                when: spec.opt_str("when").map(str::to_string),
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

fn run(line: &str, session: Option<&str>) {
    let Ok(shell) = Shell::detect() else {
        return;
    };
    let mut cmd = shell.command(line);
    cmd.env("MYPI_SESSION", session.unwrap_or("MyPi"));
    let _ = Process::spawn_detached(Origin::Frontend, &mut cmd);
}
