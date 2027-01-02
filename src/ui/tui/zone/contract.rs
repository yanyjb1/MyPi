// The zone contract: the vocabulary the app and the major zones share.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use ratatui::text::Line;
use serde_json::Value;

use crate::ui::tui::action::{Action, Key, KeyCode};
use crate::ui::tui::theme::Palette;

// The wire's frame and the session's window, named here so that no zone reaches past this file.
pub use crate::ui::session::Frame;
pub use crate::ui::session::Structure;

// A zone's claim on input: one concrete key, or a class.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    Key(Key),
    // Any printable character.
    AnyChar,
    // A bracketed paste.
    Paste,
    // A wheel notch, either direction.
    Wheel,
    // A wheel notch with shift held.
    WheelShift,
}

impl Claim {
    // The claim one action falls under.
    pub fn of(action: &Action) -> Claim {
        match action {
            Action::Key(key) => Claim::Key(*key),
            Action::Paste(_) => Claim::Paste,
            Action::ScrollUp { shift: false } | Action::ScrollDown { shift: false } => Claim::Wheel,
            Action::ScrollUp { shift: true } | Action::ScrollDown { shift: true } => {
                Claim::WheelShift
            }
        }
    }
}

// Whether one claim covers this action; classes match their members and this is the only place a claim is interpreted.
pub fn matches(claim: &Claim, a: &Action) -> bool {
    match claim {
        Claim::Key(k) => matches!(a, Action::Key(got) if got == k),
        Claim::AnyChar => matches!(
            a,
            Action::Key(Key {
                code: KeyCode::Char(_),
                ..
            })
        ),
        Claim::Paste => matches!(a, Action::Paste(_)),
        Claim::Wheel => matches!(
            a,
            Action::ScrollUp { shift: false } | Action::ScrollDown { shift: false }
        ),
        Claim::WheelShift => matches!(
            a,
            Action::ScrollUp { shift: true } | Action::ScrollDown { shift: true }
        ),
    }
}

// The classes a zone declares. `local` is not one: it is delivered unconditionally.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Call,
    Post,
    Subscribe,
    Stream,
    Notice,
}

impl Kind {
    // The kind of one frame; `None` = nothing a zone may declare.
    pub fn of(kind: &str, name: &str) -> Option<Kind> {
        Some(match kind {
            "call" => Kind::Call,
            "post" => Kind::Post,
            "subscribe" => Kind::Subscribe,
            "stream" if name == "notice" => Kind::Notice,
            "stream" => Kind::Stream,
            _ => return None,
        })
    }

    // The wire's kind string, for frames this front end sends.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Call => "call",
            Kind::Post => "post",
            Kind::Subscribe => "subscribe",
            Kind::Stream => "stream",
            Kind::Notice => "stream",
        }
    }
}

// One ask that never leaves this process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Local {
    // Follow one session; a `post init` answer names it.
    Attach(i64),
    Detach,
    Quit,
    // Text for the terminal's clipboard; the frame loop writes it between draws.
    Copy(String),
}

// The major zones. At most one holds the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ZoneId {
    #[default]
    Main,
    Resume,
    Tree,
    Hub,
    #[cfg(feature = "figures_in_tui")]
    Figures,
}

impl ZoneId {
    // Position in the registry.
    pub fn index(self) -> usize {
        match self {
            ZoneId::Main => 0,
            ZoneId::Resume => 1,
            ZoneId::Tree => 2,
            ZoneId::Hub => 3,
            #[cfg(feature = "figures_in_tui")]
            ZoneId::Figures => 4,
        }
    }

    // The zone a registry slot holds.
    pub fn of_index(at: usize) -> ZoneId {
        match at {
            0 => ZoneId::Main,
            1 => ZoneId::Resume,
            2 => ZoneId::Tree,
            3 => ZoneId::Hub,
            #[cfg(feature = "figures_in_tui")]
            4 => ZoneId::Figures,
            _ => ZoneId::Hub,
        }
    }
}

// What a delivery made the screen do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    // The zone keeps the screen.
    Stay,
    // The zone names its successor and leaves what it wants in the memo.
    Show {
        to: ZoneId,
        memo: Vec<(String, String)>,
    },
    // Nobody shows; the loop ends.
    Quit,
}

// One box, held by every zone and by the front end. Nothing here reads a letter.
#[derive(Debug, Clone, Default)]
pub struct Mail {
    queue: Rc<RefCell<Vec<(ZoneId, Frame)>>>,
    // Who this handle posts for.
    from: ZoneId,
}

impl Mail {
    // The handle one zone posts with: every letter it sends names it as the sender.
    pub fn at(&self, from: ZoneId) -> Mail {
        Mail {
            queue: Rc::clone(&self.queue),
            from,
        }
    }

    pub fn send(&self, frame: Frame) {
        self.queue.borrow_mut().push((self.from, frame));
    }

    // Everything posted since the last call, in posting order, with the poster of each.
    pub fn drain(&self) -> Vec<(ZoneId, Frame)> {
        std::mem::take(&mut *self.queue.borrow_mut())
    }
}

// What one zone leaves for the next. The app stores it without reading it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Memo {
    slots: RefCell<HashMap<String, String>>,
}

impl Memo {
    // Overwrite one alias.
    pub fn write(&self, alias: &str, content: &str) {
        self.slots
            .borrow_mut()
            .insert(alias.to_string(), content.to_string());
    }

    // One alias, if it is there.
    pub fn read(&self, alias: &str) -> Option<String> {
        self.slots.borrow().get(alias).cloned()
    }

    // Drop one alias.
    pub fn delete(&self, alias: &str) {
        self.slots.borrow_mut().remove(alias);
    }

    pub fn clear(&mut self) {
        self.slots.get_mut().clear();
    }
}

// The whole surface a zone is handed at boot. Nothing here reaches the server by itself.
#[derive(Debug, Clone, Default)]
pub struct Shared {
    pub mail: Mail,
    pub palette: Palette,
}

impl Shared {
    // The same box and the same color, with every letter stamped to `from`.
    pub fn at(&self, from: ZoneId) -> Shared {
        Shared {
            mail: self.mail.at(from),
            palette: self.palette.clone(),
        }
    }
}

// Terminal size, handed to a zone when it starts and again whenever the terminal changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TermSize {
    pub cols: u16,
    pub rows: u16,
}

impl TermSize {
    // Read the size out of a `local / resized` frame.
    pub fn of(content: &Value) -> Option<TermSize> {
        Some(TermSize {
            cols: content.get("cols")?.as_u64()?.try_into().ok()?,
            rows: content.get("rows")?.as_u64()?.try_into().ok()?,
        })
    }
}

// A major zone. The app only ever sees this.
pub trait Zone {
    // The post box and the palette: handed once, at boot.
    fn bind(&mut self, shared: Shared);

    // The draft's directory moved with the conversation; only the main zone keeps one.
    fn draft_moved(&mut self, _cwd: &str) {}

    // The draft became a row: its extra fields are spent.
    fn draft_cleared(&mut self) {}

    // The directory a new session would open in, if this zone keeps a draft.
    fn draft_cwd(&self) -> Option<String> {
        None
    }

    // Every input this zone consumes, declared once.
    fn keys(&self) -> Vec<Claim>;

    // The frame kinds this zone handles. `local` never appears here: it is unconditional.
    fn kinds(&self) -> &'static [Kind];

    // The app gives the screen to this zone: the size, and the memo the last zone left.
    fn start(&mut self, size: TermSize, memo: &Memo) -> Vec<Local>;

    // The conversation was entered (`Some`) or left (`None`).
    fn session(&mut self, id: Option<i64>) -> Vec<Local>;

    // One frame the zone declared (or any `local` one).
    fn event(&mut self, frame: &Frame) -> Vec<Local>;

    // One input, already resolved to this zone.
    fn action(&mut self, action: &Action) -> (Outcome, Vec<Local>);

    // One frame's side effects, before any drawing: the asks this zone owes.
    fn tick(&mut self) -> Vec<Local> {
        Vec::new()
    }

    // Bumped whenever this zone's rows would differ.
    fn revision(&self) -> u64;

    // How often time alone rewrites the rows; `None` = never.
    fn anim(&self) -> Option<Duration> {
        None
    }

    // This zone's rows for the frame.
    fn render(&mut self) -> Vec<Line<'static>>;

    // The picture this zone paints into the cells its rows left; most pages paint none.
    fn picture(&mut self) -> Option<&mut dyn crate::ui::tui::term::Picture> {
        None
    }

    // Where the hardware cursor goes, in terminal coordinates.
    fn cursor(&self) -> Option<(u16, u16)> {
        None
    }
}
