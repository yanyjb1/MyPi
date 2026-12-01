// One browser on its debugging port, whichever protocol it answers, and the tabs it holds.

pub(crate) mod bidi;
pub(crate) mod cdp;
pub(crate) mod input;
mod probe;
mod wire;

pub(crate) use wire::Knocker;

use std::sync::Arc;
use std::time::Duration;

use serde_json::json;

// The ceiling on one evaluated action, shared by the page and the pointer scripts.
pub(crate) const ACTION_TIMEOUT: Duration = Duration::from_secs(10);

// A tab as the browser lists it: what a session's slot is keyed by, and what its socket is.
#[derive(Debug, Clone)]
pub(crate) struct Tab {
    pub(crate) id: String,
    pub(crate) ws_url: String, // CDP only: the socket to speak on; empty for a BiDi tab
}

// Whether a call sees the page's own globals or the isolated world beside them.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum World {
    Isolated,
    Main,
}

// The keys the domain presses, named so neither protocol's spelling leaks out.
#[derive(Clone, Copy)]
pub(crate) enum Key {
    Home,
    ArrowDown,
    Enter,
    SelectAll,
}

// A rectangle in document coordinates: what an element screenshot clips to.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Clip {
    pub(crate) x: f64,
    pub(crate) y: f64,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

// One page as any kernel answers for it: what the domain asks of a tab, nothing of a protocol.
pub(crate) trait View: Send {
    fn navigate(&mut self, url: &str, budget: Duration) -> anyhow::Result<()>;
    fn url(&mut self, budget: Duration) -> anyhow::Result<String>;
    fn eval(
        &mut self,
        script: &str,
        world: World,
        budget: Duration,
    ) -> anyhow::Result<serde_json::Value>;
    fn html(&mut self, budget: Duration) -> anyhow::Result<String>;
    fn shot(&mut self, full: bool, clip: Option<Clip>, budget: Duration)
    -> anyhow::Result<Vec<u8>>;
    fn raise(&mut self, budget: Duration) -> anyhow::Result<()>;
    fn move_to(&mut self, x: f64, y: f64) -> anyhow::Result<()>;
    fn hold(&mut self, x: f64, y: f64, click: u32) -> anyhow::Result<()>;
    fn drag_to(&mut self, x: f64, y: f64) -> anyhow::Result<()>;
    fn release(&mut self, x: f64, y: f64, click: u32) -> anyhow::Result<()>;
    fn wheel(&mut self, x: f64, y: f64, down: i64) -> anyhow::Result<()>;
    fn insert(&mut self, text: &str) -> anyhow::Result<()>;
    fn type_char(&mut self, cluster: &str) -> anyhow::Result<()>;
    fn key(&mut self, key: Key) -> anyhow::Result<()>;
}

// The kernel a browser answered on, found by asking rather than by naming an executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kernel {
    Cdp,
    Bidi,
}

// A browser on a port: which protocol it speaks, and how to add, list and drop its tabs.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Seat {
    kernel: Kernel,
    pub(crate) port: u16,
}

impl Seat {
    pub(crate) fn probe(port: u16) -> anyhow::Result<Seat> {
        probe::seat(port)
    }

    pub(crate) fn tabs(&self) -> anyhow::Result<Vec<Tab>> {
        match self.kernel {
            Kernel::Cdp => cdp::tabs(self.port),
            Kernel::Bidi => bidi::tabs(self.port),
        }
    }

    pub(crate) fn open(&self, url: &str) -> anyhow::Result<Tab> {
        match self.kernel {
            Kernel::Cdp => cdp::open(self.port, url),
            Kernel::Bidi => bidi::open_tab(self.port, url),
        }
    }

    pub(crate) fn shut(&self, id: &str) {
        match self.kernel {
            Kernel::Cdp => cdp::shut(self.port, id),
            Kernel::Bidi => bidi::shut(self.port, id),
        }
    }

    pub(crate) fn view(&self, tab: &Tab, knocker: Arc<Knocker>) -> anyhow::Result<Box<dyn View>> {
        match self.kernel {
            Kernel::Cdp => Ok(Box::new(cdp::Cdp::connect(tab, knocker)?)),
            Kernel::Bidi => Ok(Box::new(bidi::Bidi::connect(self.port, tab, knocker)?)),
        }
    }
}

// A selector as the JavaScript literal the page-side scripts expect.
pub(crate) fn quoted(script: &str, selector: &str) -> String {
    script.replace("%SELECTOR%", &json!(selector).to_string())
}

// One key per grapheme cluster, so a composed character is not split into a base and a mark.
pub(crate) fn clusters(value: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut mark = false;
    for character in value.chars() {
        let joining = matches!(character, '\u{200d}' | '\u{fe0f}')
            || (0x300..=0x36f).contains(&(character as u32));
        match (mark, out.last_mut()) {
            (true, Some(last)) => last.push(character),
            _ => out.push(character.to_string()),
        }
        mark = joining;
    }
    out
}
