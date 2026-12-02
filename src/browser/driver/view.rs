// The contract a tab answers in: what a tab is, and the page every protocol presents.

use std::time::Duration;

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
