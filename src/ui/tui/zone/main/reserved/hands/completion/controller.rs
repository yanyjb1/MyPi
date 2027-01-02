// The completion hand: the reserved zone hires it, and it borrows the popup's keys.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use super::engine::{self, Completion, Look, Scan};
use super::popup::CompletionPopup;
use crate::ui::tui::action::{Key, KeyCode};
use crate::ui::tui::lang::Lang;
use crate::ui::tui::theme::Accent;
use crate::ui::tui::zone::Claim;
use crate::ui::tui::zone::main::desk::Reply;
use crate::ui::tui::zone::main::input::command;
use crate::ui::tui::zone::main::reserved::hand::{Hand, Report, key};
use crate::ui::tui::zone::main::reserved::pools::Pools;
use crate::ui::tui::zone::main::val::Val;

// A completion that is done: one candidate already spells the word, or the word names a command that takes no argument.
fn leaf(items: &[Completion], word: &str, at_line_start: bool) -> bool {
    items.iter().any(|c| c.insert.trim_end_matches('/') == word)
        || (at_line_start && command::lookup(word).is_some_and(|meta| meta.args.is_empty()))
}

#[derive(Default)]
pub struct CompletionService {
    popup: CompletionPopup,
    last_word: Option<(usize, String)>,
    dismissed: Option<(usize, String)>,
    names: bool,
    cwd: PathBuf,
    home: PathBuf,
    pools: Option<Pools>,
    awaiting: bool,
    anchor_col: usize,
    last: (String, usize),
    scan: Scan,
    lang: Lang,
    efforts: Vec<String>,
}

impl CompletionService {
    pub fn set_home(&mut self, home: &str) {
        let seen = PathBuf::from(home);
        if self.home != seen {
            self.home = seen;
            self.refresh_last();
        }
    }

    pub fn set_lang(&mut self, lang: Lang) {
        self.lang = lang;
    }

    pub fn set_model_entry(&mut self, entry: &Value) {
        self.efforts = entry
            .arr("reasoningEfforts")
            .iter()
            .filter_map(Value::as_str)
            .map(|rung| rung.trim().to_ascii_lowercase())
            .filter(|rung| rung.as_str() != "auto")
            .collect();
        self.refresh_last();
    }

    fn close(&mut self) {
        self.popup.close();
        self.last_word = None;
        self.scan.cancel_pending();
    }

    pub fn wait(&self) -> Option<Duration> {
        self.scan.next_wakeup()
    }

    pub fn tick(&mut self) -> bool {
        if !self.scan.poll_due() {
            return false;
        }
        // Force a re-open even when the word did not change so newly scanned entries land in the popup.
        self.last_word = None;
        self.refresh_last();
        true
    }

    fn refresh_last(&mut self) {
        let (text, cursor) = self.last.clone();
        self.refresh(&text, cursor);
    }

    fn refresh(&mut self, text: &str, cursor: usize) {
        let look = Look {
            cwd: &self.cwd,
            home: &self.home,
            pools: self.pools.as_ref(),
            lang: self.lang,
            efforts: &self.efforts,
        };
        let found = engine::suggest(text, cursor, &look, &mut self.scan);
        let spot = (found.from, found.word.clone());
        self.names = found.names;
        if self.dismissed.as_ref().is_some_and(|d| *d != spot) {
            self.dismissed = None;
        }
        let same_open = self.last_word.as_ref() == Some(&spot) && self.popup.is_open();
        if !same_open && self.dismissed.as_ref() != Some(&spot) {
            self.last_word = Some(spot);
            if found.items.is_empty() || leaf(&found.items, &found.word, found.from == 0) {
                self.popup.close();
                self.last_word = None;
            } else {
                self.popup
                    .open(found.items, found.from, cursor, found.total);
            }
        }
        self.awaiting = self.pools.is_none() && self.names;
    }

    fn on_tab(&mut self) -> Option<Reply> {
        if self.scan.flush_now() {
            self.last_word = None;
            self.refresh_last();
        }
        if !self.popup.is_open() {
            self.refresh_last();
            if self.popup.items().len() == 1 {
                return self.popup.accept();
            }
            return None;
        }
        let word = self
            .last_word
            .as_ref()
            .map(|(_, w)| w.as_str())
            .unwrap_or_default();
        self.popup
            .accept_common_prefix(word)
            .or_else(|| self.popup.accept())
    }
}

impl Hand for CompletionService {
    fn arrived(&mut self) {
        self.awaiting = false;
    }

    fn place(&mut self, cwd: &str) {
        if self.cwd.as_path() != Path::new(cwd) {
            self.cwd = PathBuf::from(cwd);
        }
    }

    fn pools(&mut self, pools: &Pools) {
        self.pools = Some(pools.clone());
        self.awaiting = false;
        self.refresh_last();
    }

    fn ready(&self) -> bool {
        !self.awaiting && self.popup.is_open()
    }

    fn report(&self) -> Report {
        Report {
            rows: self.popup.locked_height().unwrap_or(1) as u16,
            keys: COMPLETION_KEYS,
        }
    }

    fn stays(&self) -> bool {
        self.awaiting || self.popup.is_open() || self.scan.has_pending()
    }

    fn text(&mut self, text: &str, cursor: usize) {
        self.last = (text.to_string(), cursor);
        self.refresh(text, cursor);
    }

    fn col(&mut self, col: u16) {
        self.anchor_col = engine::anchor_column(&self.last.0, self.last.1, col as usize);
    }

    fn on_key(&mut self, key: &Key) -> Option<Reply> {
        match key.code {
            KeyCode::Esc => {
                if self.popup.is_open() {
                    self.dismissed = self.last_word.clone();
                }
                self.close();
                None
            }
            KeyCode::Up => {
                self.popup.move_selection(-1);
                None
            }
            KeyCode::Down => {
                self.popup.move_selection(1);
                None
            }
            KeyCode::Tab | KeyCode::Enter => self.on_tab(),
            _ => None,
        }
    }

    fn draw(&self, width: u16, rows: u16, accent: &Accent) -> Vec<ratatui::text::Line<'static>> {
        super::popup::render(
            &self.popup,
            width,
            usize::from(rows),
            self.anchor_col,
            accent,
        )
    }

    fn left(&mut self) {
        self.close();
        self.awaiting = false;
    }
}

const COMPLETION_KEYS: &[Claim] = &[
    key(KeyCode::Esc),
    key(KeyCode::Up),
    key(KeyCode::Down),
    key(KeyCode::Tab),
    key(KeyCode::Enter),
];
