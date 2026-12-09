// Chromium's DevTools protocol: the HTTP endpoints that name tabs, and one socket per tab.

use anyhow::{Context as _, anyhow};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;

use super::wire::{Knocker, Wire};
use super::{Clip, Key, Tab, View, World};
use crate::browser::halt;
use crate::platform::http::{self, Method, Request as Http};

const SHORT: Duration = Duration::from_secs(10);

// A tab as Chromium lists it on `/json/list`.
#[derive(Deserialize)]
struct Listed {
    id: String,
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(rename = "webSocketDebuggerUrl", default)]
    ws_url: String,
}

pub(crate) fn tabs(port: u16) -> anyhow::Result<Vec<Tab>> {
    let url = format!("http://127.0.0.1:{port}/json/list");
    let mut request = Http::get(url);
    request
        .headers
        .push(("Host".to_string(), format!("127.0.0.1:{port}")));
    let mut response =
        http::fetch(request, Some(SHORT)).map_err(|e| anyhow!("json/list failed: {e}"))?;
    if !(200..300).contains(&response.status) {
        anyhow::bail!("json/list failed: HTTP {}", response.status);
    }
    let text = std::io::read_to_string(&mut response.body).context("reading /json/list")?;
    let listed: Vec<Listed> = serde_json::from_str(&text).context("parsing /json/list")?;
    Ok(listed
        .into_iter()
        .filter(|one| one.kind == "page")
        .map(|one| Tab {
            id: one.id,
            ws_url: one.ws_url,
        })
        .collect())
}

pub(crate) fn open(port: u16, url: &str) -> anyhow::Result<Tab> {
    let endpoint = format!(
        "http://127.0.0.1:{port}/json/new?{}",
        crate::platform::url::encode_query(url)
    );
    // Chromium 111 and later answer GET with 405, so a tab is opened with PUT.
    let request = Http {
        method: Method::Put,
        url: endpoint,
        headers: vec![("Host".to_string(), format!("127.0.0.1:{port}"))],
        body: Vec::new().into(),
    };
    let mut response =
        http::fetch(request, Some(SHORT)).map_err(|e| anyhow!("json/new failed: {e}"))?;
    if !(200..300).contains(&response.status) {
        anyhow::bail!("json/new failed: HTTP {}", response.status);
    }
    let text = std::io::read_to_string(&mut response.body).context("reading /json/new")?;
    let one: Listed = serde_json::from_str(&text).context("parsing /json/new")?;
    Ok(Tab {
        id: one.id,
        ws_url: one.ws_url,
    })
}

pub(crate) fn shut(port: u16, id: &str) {
    let endpoint = format!("http://127.0.0.1:{port}/json/close/{id}");
    let mut request = Http::get(endpoint);
    request
        .headers
        .push(("Host".to_string(), format!("127.0.0.1:{port}")));
    let _ = http::fetch(request, Some(SHORT));
}

// One Chromium tab: a socket, the frame holding its isolated world, and that world's context.
pub(crate) struct Cdp {
    wire: Wire,
    frame: String,
    isolated: Option<i64>, // the isolated world's context, remade after every navigation
}

impl Cdp {
    pub(crate) fn connect(tab: &Tab, knocker: Arc<Knocker>) -> anyhow::Result<Cdp> {
        if tab.ws_url.is_empty() {
            return Err(anyhow!(halt::Missing));
        }
        let mut view = Cdp {
            wire: Wire::connect(&tab.ws_url, knocker)?,
            frame: String::new(),
            isolated: None,
        };
        let tree = view.wire.call("Page.getFrameTree", json!({}), SHORT)?;
        view.frame = tree
            .pointer("/frameTree/frame/id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        // The page is told it is being watched, so asking whether it has focus answers like a person's window.
        view.wire
            .call(
                "Emulation.setFocusEmulationEnabled",
                json!({"enabled": true}),
                SHORT,
            )
            .ok();
        Ok(view)
    }

    fn context(&mut self) -> anyhow::Result<i64> {
        if let Some(context) = self.isolated {
            return Ok(context);
        }
        let world = self.wire.call(
            "Page.createIsolatedWorld",
            json!({"frameId": self.frame, "worldName": "mypi", "grantUniversalAccess": false}),
            SHORT,
        )?;
        let id = world
            .get("executionContextId")
            .and_then(Value::as_i64)
            .ok_or_else(|| anyhow!("Page.createIsolatedWorld: no context id"))?;
        self.isolated = Some(id);
        Ok(id)
    }

    // One keyboard event, with the fields Chromium reads out of a real press.
    fn key_event(&mut self, kind: &str, key: &str, code: &str, points: i64) -> anyhow::Result<()> {
        self.wire
            .call(
                "Input.dispatchKeyEvent",
                json!({"type": kind, "key": key, "code": code, "windowsVirtualKeyCode": points}),
                SHORT,
            )
            .map(|_| ())
    }

    // One Runtime.evaluate against the frame's isolated world, remade as needed.
    fn evaluate(&mut self, script: &str, world: World, budget: Duration) -> anyhow::Result<Value> {
        let mut params = json!({"expression": script, "returnByValue": true, "awaitPromise": true});
        if world == World::Isolated {
            params["contextId"] = json!(self.context()?);
        }
        self.wire.call("Runtime.evaluate", params, budget)
    }
}

impl View for Cdp {
    fn navigate(&mut self, url: &str, budget: Duration) -> anyhow::Result<()> {
        self.wire.call("Page.enable", json!({}), SHORT).ok();
        let answer = self
            .wire
            .call("Page.navigate", json!({"url": url}), budget)?;
        // A refused navigation still answers Ok over the socket, with the reason in errorText; ERR_ABORTED is a redirect replacing this load, not a failure.
        if let Some(error) = answer.get("errorText").and_then(Value::as_str)
            && !error.is_empty()
            && !error.contains("ERR_ABORTED")
        {
            anyhow::bail!("navigating to {url} failed: {error}");
        }
        // A new document takes the isolated world with it.
        self.isolated = None;
        Ok(())
    }

    fn url(&mut self, budget: Duration) -> anyhow::Result<String> {
        Ok(self
            .eval("location.href", World::Isolated, budget)?
            .as_str()
            .unwrap_or_default()
            .to_string())
    }

    fn eval(&mut self, script: &str, world: World, budget: Duration) -> anyhow::Result<Value> {
        // An isolated context dies with its document; a page that moved on remaps it and retries once.
        let answer = match self.evaluate(script, world, budget) {
            Err(e) if world == World::Isolated && halt::is_missing(&e) => {
                self.isolated = None;
                self.evaluate(script, world, budget)?
            }
            other => other?,
        };
        if let Some(details) = answer.get("exceptionDetails") {
            let text = details
                .pointer("/exception/description")
                .and_then(Value::as_str)
                .unwrap_or("the page raised")
                .to_string();
            return Err(anyhow!("{text}"));
        }
        Ok(answer
            .pointer("/result/value")
            .cloned()
            .unwrap_or(Value::Null))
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
        let mut params = json!({"format": "png"});
        match clip {
            Some(clip) => {
                params["clip"] = json!({"x": clip.x, "y": clip.y, "width": clip.width, "height": clip.height, "scale": 1});
                params["captureBeyondViewport"] = json!(true);
            }
            None if full => params["captureBeyondViewport"] = json!(true),
            None => {}
        }
        let answer = self.wire.call("Page.captureScreenshot", params, budget)?;
        let data = answer
            .get("data")
            .and_then(Value::as_str)
            .ok_or_else(|| anyhow!("no screenshot data"))?;
        crate::browser::url::base64_decode(data)
    }

    fn raise(&mut self, budget: Duration) -> anyhow::Result<()> {
        self.wire
            .call("Page.bringToFront", json!({}), budget)
            .map(|_| ())
    }

    fn move_to(&mut self, x: f64, y: f64) -> anyhow::Result<()> {
        self.wire
            .call(
                "Input.dispatchMouseEvent",
                json!({"type": "mouseMoved", "x": x, "y": y}),
                SHORT,
            )
            .map(|_| ())
    }

    // The button goes down and stays down, so the next move is carried as a drag rather than a hover.
    fn hold(&mut self, x: f64, y: f64, click: u32) -> anyhow::Result<()> {
        let down = json!({"type": "mousePressed", "button": "left", "buttons": 1, "clickCount": click, "x": x, "y": y});
        self.wire
            .call("Input.dispatchMouseEvent", down, SHORT)
            .map(|_| ())
    }

    fn drag_to(&mut self, x: f64, y: f64) -> anyhow::Result<()> {
        let moved = json!({"type": "mouseMoved", "button": "left", "buttons": 1, "x": x, "y": y});
        self.wire
            .call("Input.dispatchMouseEvent", moved, SHORT)
            .map(|_| ())
    }

    fn release(&mut self, x: f64, y: f64, click: u32) -> anyhow::Result<()> {
        let up = json!({"type": "mouseReleased", "button": "left", "buttons": 0, "clickCount": click, "x": x, "y": y});
        self.wire
            .call("Input.dispatchMouseEvent", up, SHORT)
            .map(|_| ())
    }

    fn wheel(&mut self, x: f64, y: f64, down: i64) -> anyhow::Result<()> {
        self.wire
            .call(
                "Input.dispatchMouseEvent",
                json!({"type": "mouseWheel", "x": x, "y": y, "deltaX": 0, "deltaY": down}),
                SHORT,
            )
            .map(|_| ())
    }

    fn insert(&mut self, text: &str) -> anyhow::Result<()> {
        // A long value arrives at once: that is a paste, not a hand spelling out every letter.
        self.wire
            .call("Input.insertText", json!({"text": text}), SHORT)
            .map(|_| ())
    }

    // One character as a real press: the down carries the text, and the up ends it.
    fn type_char(&mut self, cluster: &str) -> anyhow::Result<()> {
        let (code, points) = physical(cluster);
        let down = json!({"type": "keyDown", "key": cluster, "code": code, "windowsVirtualKeyCode": points, "text": cluster, "unmodifiedText": cluster});
        self.wire.call("Input.dispatchKeyEvent", down, SHORT)?;
        self.key_event("keyUp", cluster, &code, points)
    }

    fn key(&mut self, key: Key) -> anyhow::Result<()> {
        if let Key::SelectAll = key {
            self.wire.call(
                "Input.dispatchKeyEvent",
                json!({"type": "rawKeyDown", "key": "a", "code": "KeyA", "windowsVirtualKeyCode": 65, "modifiers": 2}),
                SHORT,
            )?;
            return self.key_event("keyUp", "a", "KeyA", 65);
        }
        let (name, code, points) = match key {
            Key::Home => ("Home", "Home", 36),
            Key::ArrowDown => ("ArrowDown", "ArrowDown", 40),
            Key::Enter => ("Enter", "Enter", 13),
            Key::SelectAll => unreachable!("answered above"),
        };
        self.key_event("rawKeyDown", name, code, points)?;
        self.key_event("keyUp", name, code, points)
    }
}

// The US layout's code and virtual key for one cluster; a cluster with no key of its own still arrives on the down.
fn physical(cluster: &str) -> (String, i64) {
    let mut chars = cluster.chars();
    let (Some(only), None) = (chars.next(), chars.next()) else {
        return (String::new(), 0);
    };
    let upper = only.to_ascii_uppercase();
    match only {
        'a'..='z' | 'A'..='Z' => (format!("Key{upper}"), upper as i64),
        '0'..='9' => (format!("Digit{only}"), only as i64),
        ' ' => ("Space".to_string(), 32),
        '.' => ("Period".to_string(), 190),
        ',' => ("Comma".to_string(), 188),
        ';' => ("Semicolon".to_string(), 186),
        '\'' => ("Quote".to_string(), 222),
        '`' => ("Backquote".to_string(), 192),
        '-' => ("Minus".to_string(), 189),
        '=' => ("Equal".to_string(), 187),
        '[' => ("BracketLeft".to_string(), 219),
        ']' => ("BracketRight".to_string(), 221),
        '\\' => ("Backslash".to_string(), 220),
        '/' => ("Slash".to_string(), 191),
        _ => (String::new(), 0),
    }
}
