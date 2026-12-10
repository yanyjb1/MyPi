// The figures page: one picture of this conversation on screen at a time.

use ratatui::layout::Rect;
use ratatui::text::Line;
use serde_json::{Value, json};

use super::collect::{self, Picture};
use super::fetch::{Fetcher, State};
use super::paint::Painting;
use super::render;
use crate::ui::tui::action::{Action, Key, KeyCode, Mods};
use crate::ui::tui::lang::Lang;
use crate::ui::tui::term::Picture as Painted;
use crate::ui::tui::theme::Accent;
use crate::ui::tui::zone::page::Panel;
use crate::ui::tui::zone::{
    Claim, Frame, Kind, Local, Memo, Outcome, Shared, TermSize, Zone, ZoneId,
};

// No modifiers held.
const PLAIN: Mods = Mods {
    ctrl: false,
    alt: false,
    shift: false,
};

// The display language the page is written in.
const LANG_KEY: &str = Lang::KEY;

// The classes the page reads.
const KINDS: &[Kind] = &[Kind::Call, Kind::Stream];

// How often the page looks back while a picture is on its way.
const WAIT: std::time::Duration = std::time::Duration::from_millis(200);

#[derive(Default)]
pub struct FiguresZone {
    // The post box and the palette.
    shared: Shared,

    // The conversation this page reads.
    session: Option<i64>,

    // The cells the page was last handed.
    size: Option<TermSize>,

    // The display language; `en` until the config answers.
    lang: Lang,

    // Every picture the conversation's assistant wrote, in the order it wrote them.
    pictures: Vec<Picture>,

    // The picture on show.
    at: usize,

    // Something is out as an ask and not answered yet.
    asking: bool,

    // What each address holds, and the door its answer rings.
    fetch: Fetcher,

    // The picture as the terminal draws it, with the address and the cells it was built for.
    painting: Option<(String, Rect, Painting)>,

    // The cells the last page left for the picture.
    area: Rect,

    // Bumped whenever the page's rows or its picture would differ.
    rev: u64,
}

impl FiguresZone {
    pub(super) fn term(&self) -> TermSize {
        self.size.unwrap_or(TermSize { cols: 80, rows: 24 })
    }

    pub(super) fn lang(&self) -> Lang {
        self.lang
    }

    pub(super) fn accent(&self) -> Accent {
        self.shared.palette.get()
    }

    pub(super) fn count(&self) -> usize {
        self.pictures.len()
    }

    pub(super) fn at(&self) -> usize {
        self.at
    }

    pub(super) fn shown(&self) -> Option<&Picture> {
        self.pictures.get(self.at)
    }

    pub(super) fn state(&mut self, url: &str) -> State {
        self.fetch.state(url)
    }

    fn bump(&mut self) {
        self.rev = self.rev.wrapping_add(1);
    }

    // Move the page by `delta` pictures, staying inside the list.
    fn step(&mut self, delta: i64) {
        let count = self.count();
        if count == 0 {
            return;
        }
        self.at = (self.at as i64 + delta).clamp(0, count as i64 - 1) as usize;
        self.painting = None;
        self.bump();
    }

    fn edge(&mut self, last: bool) {
        if self.count() == 0 {
            return;
        }
        self.at = if last { self.count() - 1 } else { 0 };
        self.painting = None;
        self.bump();
    }

    fn back(&self) -> Outcome {
        Outcome::Show {
            to: ZoneId::Main,
            memo: Vec::new(),
        }
    }

    // Every picture this conversation's assistant ever drew, out of the blocks an answer carried.
    fn collect(&mut self, blocks: &Value) {
        let Some(rows) = blocks.as_array() else {
            return;
        };
        let mut pictures = Vec::new();
        for row in rows {
            if row.get("kind").and_then(Value::as_str) != Some("assistant") {
                continue;
            }
            let text = row
                .get("content")
                .and_then(Value::as_str)
                .or_else(|| row.get("text").and_then(Value::as_str))
                .unwrap_or_default();
            pictures.extend(collect::of(text));
        }
        // The page opens on the newest picture; a reader already looking at one keeps it.
        let shown = self.shown().map(|each| each.url.clone());
        let newest = pictures.len().saturating_sub(1);
        self.at = shown
            .and_then(|url| pictures.iter().position(|each| each.url == url))
            .unwrap_or(newest);
        self.pictures = pictures;
        self.painting = None;
        self.bump();
    }
}

impl Zone for FiguresZone {
    fn bind(&mut self, shared: Shared) {
        self.shared = shared;
    }

    fn keys(&self) -> Vec<Claim> {
        let plain = |code| Claim::Key(Key { code, mods: PLAIN });
        vec![
            plain(KeyCode::Esc),
            plain(KeyCode::Char('q')),
            plain(KeyCode::Char('h')),
            plain(KeyCode::Char('l')),
            plain(KeyCode::Left),
            plain(KeyCode::Right),
            plain(KeyCode::Home),
            plain(KeyCode::End),
            Claim::Wheel,
        ]
    }

    fn kinds(&self) -> &'static [Kind] {
        KINDS
    }

    fn start(&mut self, size: TermSize, _memo: &Memo) -> Vec<Local> {
        self.size = Some(size);
        self.shared
            .mail
            .send(Frame::new("call", "config", json!({"key": LANG_KEY})));
        if let Some(session) = self.session
            && !self.asking
        {
            self.asking = true;
            self.shared
                .mail
                .send(Frame::new("call", "init", json!({"session": session})));
        }
        self.bump();
        Vec::new()
    }

    fn session(&mut self, id: Option<i64>) -> Vec<Local> {
        self.session = id;
        self.pictures.clear();
        self.at = 0;
        self.asking = false;
        self.painting = None;
        self.bump();
        Vec::new()
    }

    fn event(&mut self, frame: &Frame) -> Vec<Local> {
        match (frame.kind.as_str(), frame.name.as_str()) {
            ("call", "init") => {
                if let Some(rows) = frame.payload.get("blocks") {
                    self.collect(rows);
                }
                // Every structural range of the conversation: the newest blocks alone cannot name every picture.
                let ranges: Vec<Value> = frame
                    .payload
                    .get("structure")
                    .and_then(Value::as_array)
                    .map(|groups| {
                        groups
                            .iter()
                            .filter_map(|group| group.get("ranges").and_then(Value::as_array))
                            .flatten()
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();
                match (self.session, ranges.is_empty()) {
                    (Some(session), false) => {
                        self.asking = true;
                        self.shared.mail.send(Frame::new(
                            "call",
                            "blocks",
                            json!({"session": session, "ranges": ranges}),
                        ));
                    }
                    _ => self.asking = false,
                }
                self.bump();
            }
            ("call", "blocks") => {
                self.asking = false;
                if let Some(rows) = frame.payload.get("blocks") {
                    self.collect(rows);
                }
            }
            ("call", "config") => {
                if frame.payload.get("key").and_then(Value::as_str) == Some(LANG_KEY)
                    && let Some(lang) = frame
                        .payload
                        .get("value")
                        .and_then(Value::as_str)
                        .and_then(Lang::parse)
                {
                    self.lang = lang;
                    self.bump();
                }
            }
            ("local", "resized") => {
                if let Some(size) = TermSize::of(&frame.payload) {
                    self.size = Some(size);
                    self.painting = None;
                    self.bump();
                }
            }
            _ => {}
        }
        Vec::new()
    }

    fn action(&mut self, action: &Action) -> (Outcome, Vec<Local>) {
        match action {
            Action::ScrollUp { .. } => self.step(-1),
            Action::ScrollDown { .. } => self.step(1),
            Action::Paste(_) => {}
            Action::Key(key) => match key.code {
                KeyCode::Esc | KeyCode::Char('q') => return (self.back(), Vec::new()),
                KeyCode::Char('h') | KeyCode::Left => self.step(-1),
                KeyCode::Char('l') | KeyCode::Right => self.step(1),
                KeyCode::Home => self.edge(false),
                KeyCode::End => self.edge(true),
                _ => {}
            },
        }
        (Outcome::Stay, Vec::new())
    }

    fn tick(&mut self) -> Vec<Local> {
        if self.fetch.drain() {
            self.painting = None;
            self.bump();
        }
        Vec::new()
    }

    fn anim(&self) -> Option<std::time::Duration> {
        self.fetch.busy().then_some(WAIT)
    }

    fn revision(&self) -> u64 {
        self.rev
    }

    fn render(&mut self) -> Vec<Line<'static>> {
        let panel: Panel = render::lines(self);
        self.area = panel.body_area();
        panel.draw(Vec::new())
    }

    // The picture the page paints, rebuilt only when the address or the cells moved.
    fn picture(&mut self) -> Option<&mut dyn Painted> {
        let url = self.pictures.get(self.at)?.url.clone();
        let settled = self
            .painting
            .as_ref()
            .is_some_and(|(shown, area, _)| *shown == url && *area == self.area);
        if !settled {
            let image = self.fetch.ready(&url)?;
            self.painting = Some((url, self.area, Painting::new(image, self.area)));
        }
        let (_, _, painting) = self.painting.as_mut()?;
        Some(painting)
    }

    fn cursor(&self) -> Option<(u16, u16)> {
        None
    }
}
