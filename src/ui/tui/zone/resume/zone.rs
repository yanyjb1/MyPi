// The session picker: a full-screen list of stored sessions.

use std::path::PathBuf;

use serde_json::{Value, json};

use super::render;
use crate::ui::tui::action::{Action, KeyCode};
use crate::ui::tui::lang::Lang;
use crate::ui::tui::zone::page::{Picker, back, list_keys, plain_key, read_lang};
use crate::ui::tui::zone::{Claim, Frame, Kind, Local, Memo, Outcome, Shared, TermSize, Val, Zone};

// The one configuration key this zone reads: a fixed offset like `UTC+8`.
const TZ_KEY: &str = "config.server.platform.timezone";
// Rows per page.
const PAGE: i64 = 8;

// Which sessions the list shows.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Scope {
    // Only sessions that ran under the current directory.
    #[default]
    Current,
    // Every session on this machine.
    All,
}

impl Scope {
    fn toggled(self) -> Self {
        match self {
            Scope::Current => Scope::All,
            Scope::All => Scope::Current,
        }
    }
}

// One stored session, as the answer carried it.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub id: i64,
    pub name: Option<String>,
    pub started_at: String,
    pub cwd: Option<String>,
    // The first user message, when the answer carries it.
    pub preview: Option<String>,
    // The session's size, when the answer carries it.
    pub bytes: Option<i64>,
    // The time of the session's last block; the age counts from it.
    pub last_ts: Option<String>,
    // How many memos the session holds.
    pub memos: i64,
    // Most recently active branch in this session tree.
    pub active_session: Option<i64>,
    // Total branches in this session tree.
    pub branches: i64,
}

impl Row {
    fn of(value: &Value) -> Option<Row> {
        Some(Row {
            id: value.i64("id")?,
            name: value.get("name")?.as_str().map(str::to_string),
            started_at: value.opt_str("started_at")?.to_string(),
            cwd: value.get("cwd")?.as_str().map(str::to_string),
            preview: value.opt_str("first_user").map(str::to_string),
            bytes: value.i64("bytes"),
            last_ts: value.opt_str("last_ts").map(str::to_string),
            memos: value.i64("memos").unwrap_or(0),
            active_session: value.i64("active_session"),
            branches: value.i64("branches").unwrap_or(1),
        })
    }
}

#[derive(Default)]
pub struct ResumeZone {
    pub(super) shared: Shared,
    pub(super) size: Option<TermSize>,
    pub(super) picker: Picker<Row>,
    pub(super) scope: Scope,
    cwd: Option<PathBuf>,
    // Whether a list ever arrived: tells "empty" from "not yet".
    pub(super) loaded: bool,
    // The row a Delete armed; Enter confirms, anything else cancels.
    pub(super) pending_delete: Option<i64>,
    // The last answer refused something; the render shows it.
    pub(super) failed: bool,
    // The list itself was refused: the render says why instead of "no sessions".
    pub(super) error: Option<String>,
    // The server's opening word: what the configuration had to say, drawn above the list.
    pub(super) opening: Vec<String>,
    // The language a refusal is said in; `en` until the config answers.
    pub(super) lang: Lang,
    // Bumped whenever this zone's rows would differ.
    rev: u64,
}

impl ResumeZone {
    // The list is refetched every time: it is a fact about the outside.
    fn list(&self) {
        let under = match self.scope {
            Scope::Current => Some(
                self.cwd
                    .as_deref()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_else(|| ".".to_string()),
            ),
            Scope::All => None,
        };
        self.shared
            .mail
            .send(Frame::new("call", "sessions", json!({"under": under})));
    }

    fn load(&mut self, content: &Value) {
        self.error = None;
        let rows = content.arr("rows").iter().filter_map(Row::of).collect();
        self.picker.replace(rows, haystack);
        self.picker.set_scroll(0);
        self.loaded = true;
    }

    fn selected_id(&self) -> Option<i64> {
        self.picker.row().map(|row| row.id)
    }

    fn bump(&mut self) {
        self.rev = self.rev.wrapping_add(1);
    }

    fn act(&mut self, action: &Action) -> (Outcome, Vec<Local>) {
        if let Action::Key(key) = action {
            if !matches!(key.code, KeyCode::Enter | KeyCode::Delete | KeyCode::Esc) {
                self.pending_delete = None;
            }
            match key.code {
                KeyCode::Delete => {
                    self.pending_delete = self.selected_id();
                    return (Outcome::Stay, Vec::new());
                }
                KeyCode::Esc => return (back(), Vec::new()),
                KeyCode::Enter => {
                    let Some(row) = self.picker.row().cloned() else {
                        return (Outcome::Stay, Vec::new());
                    };
                    if self.pending_delete == Some(row.id) {
                        self.failed = false;
                        self.shared.mail.send(Frame::new(
                            "post",
                            "delete",
                            json!({"session": row.id}),
                        ));
                        self.list();
                        return (Outcome::Stay, Vec::new());
                    }
                    let target = row.active_session.unwrap_or(row.id);
                    return (back(), vec![Local::Attach(target)]);
                }
                KeyCode::Tab => {
                    self.scope = self.scope.toggled();
                    self.list();
                    return (Outcome::Stay, Vec::new());
                }
                _ => {}
            }
        }
        let _ =
            self.picker.handle_nav(action, PAGE, 1) || self.picker.handle_filter(action, haystack);
        (Outcome::Stay, Vec::new())
    }
}

// Everything about one session the filter can match on.
pub(crate) fn haystack(row: &Row) -> String {
    format!(
        "{} {} {} {}",
        row.id,
        row.name.as_deref().unwrap_or(""),
        row.preview.as_deref().unwrap_or(""),
        row.cwd.as_deref().unwrap_or("")
    )
    .to_lowercase()
}

// The first line: an explicit name, else the first user message, else a synthesized label.
pub(crate) fn title(row: &Row) -> String {
    if let Some(name) = &row.name {
        return name.clone();
    }
    if let Some(first) = preview_text(row) {
        return first;
    }
    display_name(row)
}

// The preview line: only named sessions draw their first message (it is the title otherwise).
pub(crate) fn preview(row: &Row) -> Option<String> {
    row.name.as_ref()?;
    preview_text(row)
}

fn preview_text(row: &Row) -> Option<String> {
    let first = row.preview.as_deref()?.lines().next().unwrap_or("").trim();
    (!first.is_empty()).then(|| first.to_string())
}

// `MM-DD:HH-MMSS+first 7 chars`, the name an unnamed session is shown under.
fn display_name(row: &Row) -> String {
    let prefix: String = row
        .preview
        .as_deref()
        .map(|text| text.chars().take(7).collect())
        .unwrap_or_default();
    let t: Vec<char> = row.started_at.chars().collect();
    let part = |a: usize, b: usize| t[a..b].iter().collect::<String>();
    if t.len() >= 19 {
        format!(
            "{}-{}:{}-{}{}+{}",
            part(5, 7),
            part(8, 10),
            part(11, 13),
            part(14, 16),
            part(17, 19),
            prefix
        )
    } else {
        row.started_at.clone()
    }
}

impl Zone for ResumeZone {
    fn bind(&mut self, shared: Shared) {
        self.shared = shared;
    }

    fn keys(&self) -> Vec<Claim> {
        list_keys(true, &[plain_key(KeyCode::Delete)])
    }

    fn kinds(&self) -> &'static [Kind] {
        &[Kind::Call]
    }

    fn revision(&self) -> u64 {
        self.rev
    }

    fn start(&mut self, size: TermSize, memo: &Memo) -> Vec<Local> {
        self.size = Some(size);
        if let Some(cwd) = memo.read("cwd") {
            self.cwd = Some(cwd.into());
        }
        self.loaded = false;
        self.pending_delete = None;
        self.failed = false;
        self.error = None;
        self.picker.clear();
        self.list();
        for key in [TZ_KEY, Lang::KEY] {
            self.shared
                .mail
                .send(Frame::new("call", "config", json!({"key": key})));
        }
        self.bump();
        Vec::new()
    }

    fn session(&mut self, id: Option<i64>) -> Vec<Local> {
        if id.is_none() {
            self.picker.clear();
            self.loaded = false;
            self.pending_delete = None;
        }
        self.bump();
        Vec::new()
    }

    fn event(&mut self, frame: &Frame) -> Vec<Local> {
        match (frame.kind.as_str(), frame.name.as_str()) {
            ("call", "sessions") => {
                match crate::ui::tui::lang::refused(self.lang, &frame.payload) {
                    Some(message) => {
                        self.error = Some(message);
                        self.picker.clear_rows();
                        self.loaded = true;
                    }
                    None => self.load(&frame.payload),
                }
            }
            ("post", "delete") => self.failed = frame.payload.get("error").is_some(),
            ("call", "config") => {
                if !read_lang(frame, &mut self.lang)
                    && let Some(value) = frame.payload.opt_str("value")
                {
                    render::set_local_offset(value);
                }
            }
            ("local", "opened") => {
                if let Some(notices) = frame.payload.opt_arr("notices") {
                    self.opening = notices
                        .iter()
                        .filter_map(|notice| notice.opt_str("text"))
                        .map(str::to_string)
                        .collect();
                }
            }
            _ => {}
        }
        self.bump();
        Vec::new()
    }

    fn action(&mut self, action: &Action) -> (Outcome, Vec<Local>) {
        let out = self.act(action);
        self.bump();
        out
    }

    fn render(&mut self) -> Vec<ratatui::text::Line<'static>> {
        render::lines(self)
    }
}
