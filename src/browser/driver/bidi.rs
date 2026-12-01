// Firefox's WebDriver BiDi: one session per browser, on one socket, for every tab it holds.

use anyhow::{Context as _, anyhow};
use parking_lot::Mutex;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

use super::wire::{Knocker, Wire};
use super::{Clip, Key, Tab, View, World, clusters};
use crate::browser::url::base64_decode;

const SHORT: Duration = Duration::from_secs(10);

// A browser answers one BiDi session at a time, so every tab rides the socket that session opened: the one kept here, and the port it belongs to, so a relaunch opens a fresh one.
static SESSION: Mutex<Option<(u16, Arc<Mutex<Wire>>)>> = Mutex::new(None);

// The socket a session rides: `/session` itself, or the one the session named when it answered.
fn open(port: u16) -> anyhow::Result<Arc<Mutex<Wire>>> {
    let mut held = SESSION.lock();
    if let Some((at, wire)) = held.as_ref()
        && *at == port
    {
        return Ok(wire.clone());
    }
    let endpoint = format!("ws://127.0.0.1:{port}/session");
    let mut wire = Wire::connect(&endpoint, Knocker::new()).context("opening the BiDi session")?;
    let answer = wire.call(
        "session.new",
        json!({"capabilities": {"alwaysMatch": {"webSocketUrl": true}}}),
        SHORT,
    )?;
    // Some builds answer a socket of their own, and commands belong on that one; the rest keep the socket the session was created on.
    if let Some(socket) = answer
        .pointer("/capabilities/webSocketUrl")
        .and_then(Value::as_str)
        .filter(|url| !url.is_empty())
        && socket != endpoint
    {
        let named =
            Wire::connect(socket, Knocker::new()).context("opening the named BiDi socket")?;
        let shared = Arc::new(Mutex::new(named));
        *held = Some((port, shared.clone()));
        return Ok(shared);
    }
    let shared = Arc::new(Mutex::new(wire));
    *held = Some((port, shared.clone()));
    Ok(shared)
}

pub(crate) fn tabs(port: u16) -> anyhow::Result<Vec<Tab>> {
    let shared = open(port)?;
    let tree = shared
        .lock()
        .call("browsingContext.getTree", json!({}), SHORT)?;
    let contexts = tree.get("contexts").and_then(Value::as_array);
    let mut out = Vec::new();
    for context in contexts.into_iter().flatten() {
        let id = context
            .get("context")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        out.push(Tab {
            id: id.to_string(),
            ws_url: String::new(),
        });
    }
    Ok(out)
}

pub(crate) fn open_tab(port: u16, url: &str) -> anyhow::Result<Tab> {
    let shared = open(port)?;
    let made = shared
        .lock()
        .call("browsingContext.create", json!({"type": "tab"}), SHORT)?;
    let id = made
        .get("context")
        .and_then(Value::as_str)
        .ok_or_else(|| anyhow!("browsingContext.create answered no context"))?
        .to_string();
    shared.lock().call(
        "browsingContext.navigate",
        json!({"context": id, "url": url, "wait": "complete"}),
        Duration::from_secs(20),
    )?;
    Ok(Tab {
        id,
        ws_url: String::new(),
    })
}

pub(crate) fn shut(port: u16, id: &str) {
    let Ok(shared) = open(port) else {
        return;
    };
    let _ = shared
        .lock()
        .call("browsingContext.close", json!({"context": id}), SHORT);
}

// One Firefox tab: the socket the browser's session holds, and the context its commands name.
pub(crate) struct Bidi {
    wire: Arc<Mutex<Wire>>,
    context: String,
    knocker: Arc<Knocker>, // the page this tab answers for, so a stop reaches the shared socket
}

impl Bidi {
    pub(crate) fn connect(port: u16, tab: &Tab, knocker: Arc<Knocker>) -> anyhow::Result<Bidi> {
        Ok(Bidi {
            wire: open(port)?,
            context: tab.id.clone(),
            knocker,
        })
    }

    // Every command points the shared socket at this tab's stop first, so the abort lands on this wait.
    fn with<T>(&self, f: impl FnOnce(&mut Wire) -> anyhow::Result<T>) -> anyhow::Result<T> {
        let mut wire = self.wire.lock();
        wire.watch(&self.knocker);
        f(&mut wire)
    }

    fn actions(&mut self, actions: Value) -> anyhow::Result<()> {
        let context = &self.context;
        self.with(|wire| {
            wire.call(
                "input.performActions",
                json!({"context": context, "actions": actions}),
                SHORT,
            )
        })
        .map(|_| ())
    }

    fn pointer(&mut self, actions: Value) -> anyhow::Result<()> {
        self.actions(json!([{
            "type": "pointer",
            "id": "mouse",
            "parameters": {"pointerType": "mouse"},
            "actions": actions,
        }]))
    }
}

impl View for Bidi {
    fn navigate(&mut self, url: &str, budget: Duration) -> anyhow::Result<()> {
        let context = &self.context;
        self.with(|wire| {
            wire.call(
                "browsingContext.navigate",
                json!({"context": context, "url": url, "wait": "complete"}),
                budget,
            )
        })?;
        Ok(())
    }

    fn url(&mut self, budget: Duration) -> anyhow::Result<String> {
        let context = &self.context;
        let tree = self
            .with(|wire| wire.call("browsingContext.getTree", json!({"root": context}), budget))?;
        Ok(tree
            .pointer("/contexts/0/url")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string())
    }

    fn eval(&mut self, script: &str, world: World, budget: Duration) -> anyhow::Result<Value> {
        let mut params = json!({
            "expression": script,
            "target": {"context": self.context},
            "awaitPromise": true,
            "resultOwnership": "none",
        });
        if world == World::Isolated {
            params["sandbox"] = json!("mypi");
        }
        let answer = self.with(|wire| wire.call("script.evaluate", params, budget))?;
        if answer.pointer("/type").and_then(Value::as_str) == Some("exception") {
            let text = answer
                .pointer("/exceptionDetails/text")
                .or_else(|| answer.pointer("/type"))
                .and_then(Value::as_str)
                .unwrap_or("the page raised")
                .to_string();
            return Err(anyhow!("{text}"));
        }
        // A BiDi value arrives as a remote object: its plain form is under `value`.
        Ok(match answer.get("value") {
            Some(value) => value.clone(),
            None => match answer.get("type").and_then(Value::as_str) {
                Some("undefined") | None => Value::Null,
                _ => answer.clone(),
            },
        })
    }

    fn html(&mut self, budget: Duration) -> anyhow::Result<String> {
        let value = self.eval(
            "document.documentElement ? document.documentElement.outerHTML : ''",
            World::Isolated,
            budget,
        )?;
        Ok(match value {
            Value::String(text) => text,
            Value::Null => String::new(),
            other => other.to_string(),
        })
    }

    fn shot(
        &mut self,
        full: bool,
        clip: Option<Clip>,
        budget: Duration,
    ) -> anyhow::Result<Vec<u8>> {
        let mut params = json!({"context": self.context});
        match clip {
            Some(clip) => {
                params["origin"] = json!("document");
                params["clip"] = json!({"type": "box", "x": clip.x, "y": clip.y, "width": clip.width, "height": clip.height});
            }
            None => params["origin"] = json!(if full { "document" } else { "viewport" }),
        }
        let answer =
            self.with(|wire| wire.call("browsingContext.captureScreenshot", params, budget))?;
        let data = answer
            .get("data")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("no screenshot data"))?;
        base64_decode(data)
    }

    fn raise(&mut self, budget: Duration) -> anyhow::Result<()> {
        let context = &self.context;
        self.with(|wire| {
            wire.call(
                "browsingContext.activate",
                json!({"context": context}),
                budget,
            )
        })
        .map(|_| ())
    }

    fn move_to(&mut self, x: f64, y: f64) -> anyhow::Result<()> {
        self.pointer(json!([{"type": "pointerMove", "x": x, "y": y}]))
    }

    // A hold names its spot first, so the press lands where the cursor was walked to.
    fn hold(&mut self, x: f64, y: f64, _click: u32) -> anyhow::Result<()> {
        self.pointer(json!([
            {"type": "pointerMove", "x": x, "y": y},
            {"type": "pointerDown", "button": 0},
        ]))
    }

    // A move with the button still down is the drag itself: the pointer's own state carries the press.
    fn drag_to(&mut self, x: f64, y: f64) -> anyhow::Result<()> {
        self.pointer(json!([{"type": "pointerMove", "x": x, "y": y}]))
    }

    // The button is already where the drag left it, so the release needs no coordinates.
    fn release(&mut self, _x: f64, _y: f64, _click: u32) -> anyhow::Result<()> {
        self.pointer(json!([{"type": "pointerUp", "button": 0}]))
    }

    fn wheel(&mut self, x: f64, y: f64, down: i64) -> anyhow::Result<()> {
        self.actions(json!([{
            "type": "wheel",
            "id": "wheel",
            "actions": [{"type": "scroll", "x": x, "y": y, "deltaX": 0, "deltaY": down as f64, "origin": "viewport"}],
        }]))
    }

    // BiDi has no insert-text command, so the text arrives as the keys a person would press.
    fn insert(&mut self, text: &str) -> anyhow::Result<()> {
        let mut keys = Vec::new();
        for cluster in clusters(text) {
            keys.push(json!({"type": "keyDown", "value": cluster}));
            keys.push(json!({"type": "keyUp", "value": cluster}));
        }
        if keys.is_empty() {
            return Ok(());
        }
        self.actions(json!([{"type": "key", "id": "keyboard", "actions": keys}]))
    }

    // One cluster is already the unit a key press carries, so the same pair of actions answers one character.
    fn type_char(&mut self, cluster: &str) -> anyhow::Result<()> {
        let keys = json!([
            {"type": "keyDown", "value": cluster},
            {"type": "keyUp", "value": cluster},
        ]);
        self.actions(json!([{"type": "key", "id": "keyboard", "actions": keys}]))
    }

    fn key(&mut self, key: Key) -> anyhow::Result<()> {
        // The codepoints BiDi names for the keys it has no letter for.
        let plain = |name: &str| json!([{"type": "keyDown", "value": name}, {"type": "keyUp", "value": name}]);
        let actions = match key {
            Key::Home => plain("\u{e011}"),
            Key::ArrowDown => plain("\u{e015}"),
            Key::Enter => plain("\u{e007}"),
            Key::SelectAll => json!([
                {"type": "keyDown", "value": "\u{e009}"},
                {"type": "keyDown", "value": "a"},
                {"type": "keyUp", "value": "a"},
                {"type": "keyUp", "value": "\u{e009}"},
            ]),
        };
        self.actions(json!([{"type": "key", "id": "keyboard", "actions": actions}]))
    }
}

// A session's socket is closed when the browser goes: the next launch opens its own.
pub(crate) fn forget() {
    *SESSION.lock() = None;
}
