// Typed cross-pane cues inside the main zone: no JSON, no string keys.

pub(super) enum FromHistory {
    Tick,
    Usage,
    Busy(bool),
    Mailbox {
        prefix: Option<String>,
        suffix: Option<String>,
    },
    Cwd {
        path: String,
        temporary: bool,
    },
}

pub(super) enum FromInput {
    Echo {
        text: String,
        prefix: Option<String>,
        suffix: Option<String>,
    },
    Retract(String),
    Notice {
        level: &'static str,
        text: String,
    },
    CompactStart,
    Cwd(String),
}
