// One tab as the domain drives it: navigate, run a script, read the DOM, wait for it to settle.

use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde_json::Value;

use super::driver::input::Act;
use super::driver::{ACTION_TIMEOUT, Clip, Knocker, Seat, Tab, View, World};
use crate::browser::halt;
use crate::platform::stop::{Hook, Stop};

pub(crate) const RENDER_WAIT: Duration = Duration::from_secs(8);
const NAVIGATE_TIMEOUT: Duration = Duration::from_secs(20);

// How long one look at the page waits before it looks again, and how quiet the body must stay.
const LOOK_AGAIN: Duration = Duration::from_millis(200);
// A body that holds still this long is settled: a page painting its hits in batches leaves gaps of a few hundred milliseconds, and a shorter window reads a half-painted page.
const QUIET: u64 = 1_500;

// Whether a page was read once it had settled, or only when the budget ran out.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Settled {
    Settled,
    Forced,
}

// The sentinel a page carries: when the body last changed, and whether it finished loading. It watches structure and text, never a class or a style, so an animation cannot keep a page awake.
const SENTINEL: &str = "(() => { const w = window; \
     if (!w.__mypi) { \
       w.__mypi = {quiet: Date.now()}; \
       const obs = new MutationObserver(rs => { \
         if (rs.some(r => (r.type === 'childList' && (r.addedNodes.length || r.removedNodes.length)) \
                          || r.type === 'characterData')) w.__mypi.quiet = Date.now(); \
       }); \
       if (document.documentElement) obs.observe(document.documentElement, \
         {childList: true, subtree: true, characterData: true}); \
     } \
     return {state: document.readyState, quiet: Date.now() - w.__mypi.quiet, \
             text: document.body ? document.body.innerText.trim().length : 0}; })()";

pub(crate) struct Page {
    seat: Seat,
    tab: Tab,
    knocker: Arc<Knocker>, // one page, one stop: every connection it opens answers the same flag
    view: Mutex<Box<dyn View>>,
    act: Mutex<Act>, // the cursor this tab remembers between calls
}

impl Page {
    pub(crate) fn open(seat: Seat, tab: Tab) -> anyhow::Result<Page> {
        let knocker = Knocker::new();
        let view = seat.view(&tab, knocker.clone())?;
        Ok(Page {
            seat,
            tab,
            knocker,
            view: Mutex::new(view),
            act: Mutex::new(Act::default()),
        })
    }

    pub(crate) fn address(&self) -> anyhow::Result<String> {
        self.resilient(|view| view.url(ACTION_TIMEOUT))
    }

    pub(crate) fn navigate(&self, url: &str) -> anyhow::Result<()> {
        self.resilient(|view| view.navigate(url, NAVIGATE_TIMEOUT))
    }

    pub(crate) fn eval(&self, script: &str, world: World) -> anyhow::Result<Value> {
        self.resilient(|view| view.eval(script, world, ACTION_TIMEOUT))
    }

    pub(crate) fn html(&self) -> anyhow::Result<String> {
        self.resilient(|view| view.html(ACTION_TIMEOUT))
    }

    pub(crate) fn screenshot(&self, full: bool, selector: Option<&str>) -> anyhow::Result<Vec<u8>> {
        let clip = match selector {
            Some(selector) => Some(self.clip_of(selector)?),
            None => None,
        };
        self.resilient(|view| view.shot(full, clip, NAVIGATE_TIMEOUT))
    }

    // An element's box in document coordinates, so a clip names the same pixels whatever the scroll.
    fn clip_of(&self, selector: &str) -> anyhow::Result<Clip> {
        let script = format!(
            "(() => {{ const el = document.querySelector({selector}); \
             if (!el) return null; const r = el.getBoundingClientRect(); \
             return {{ x: r.left + window.scrollX, y: r.top + window.scrollY, \
             width: r.width, height: r.height }}; }})()",
            selector = serde_json::to_string(selector)?,
        );
        let value = self.eval(&script, World::Isolated)?;
        let number = |key: &str| value.get(key).and_then(Value::as_f64);
        let (Some(x), Some(y), Some(width), Some(height)) =
            (number("x"), number("y"), number("width"), number("height"))
        else {
            anyhow::bail!("no element matches {selector}");
        };
        if width <= 0.0 || height <= 0.0 {
            anyhow::bail!("the element has no area: {selector}");
        }
        Ok(Clip {
            x,
            y,
            width,
            height,
        })
    }

    pub(crate) fn raise(&self) -> anyhow::Result<()> {
        self.resilient(|view| view.raise(ACTION_TIMEOUT))
    }

    // Hand this page to the stop: a stop ends whatever wait it holds, on any connection.
    pub(crate) fn end_on_stop(&self, stop: &Arc<Stop>) -> Hook {
        let knocker = self.knocker.clone();
        stop.on_stop(move || knocker.abort())
    }

    pub(crate) fn click(&self, selector: &str) -> anyhow::Result<String> {
        self.act(|act, view| {
            act.click(selector, view)?;
            Ok("clicked".to_string())
        })
    }

    pub(crate) fn fill(&self, selector: &str, value: &str) -> anyhow::Result<String> {
        self.act(|act, view| {
            act.fill(selector, value, view)?;
            Ok("filled".to_string())
        })
    }

    pub(crate) fn select(&self, selector: &str, value: &str) -> anyhow::Result<String> {
        self.act(|act, view| {
            act.select(selector, value, view)?;
            Ok("selected".to_string())
        })
    }

    pub(crate) fn double_click(&self, selector: &str) -> anyhow::Result<String> {
        self.act(|act, view| {
            act.double_click(selector, view)?;
            Ok("double clicked".to_string())
        })
    }

    pub(crate) fn drag(&self, from: &str, to: &str) -> anyhow::Result<String> {
        self.act(|act, view| {
            act.drag(from, to, view)?;
            Ok("dragged".to_string())
        })
    }

    pub(crate) fn scroll(&self, pixels: i64) -> anyhow::Result<String> {
        self.resilient(|view| {
            let size = view.eval(
                "[window.innerWidth, window.innerHeight]",
                World::Isolated,
                ACTION_TIMEOUT,
            )?;
            let width = size.get(0).and_then(Value::as_f64).unwrap_or(0.0);
            let height = size.get(1).and_then(Value::as_f64).unwrap_or(0.0);
            view.wheel(width / 2.0, height / 2.0, pixels)?;
            Ok("scrolled".to_string())
        })
    }

    // Read until the body stops changing, and say whether it settled or the budget ran out.
    pub(crate) fn wait(
        &self,
        budget: Duration,
        stop: &Arc<Stop>,
    ) -> anyhow::Result<(String, Settled)> {
        let deadline = Instant::now() + budget;
        let mut last = String::new();
        let mut seen = u64::MAX;
        loop {
            match self.eval(SENTINEL, World::Isolated) {
                Ok(status) => {
                    let quiet = status.get("quiet").and_then(Value::as_u64).unwrap_or(0);
                    let text = status.get("text").and_then(Value::as_u64).unwrap_or(0);
                    let loaded = status.get("state").and_then(Value::as_str) == Some("complete");
                    if loaded && text > 0 && quiet >= QUIET {
                        return Ok((self.html()?, Settled::Settled));
                    }
                    // The DOM is serialized only when the body's text moved, so a page still painting costs a look and not a copy.
                    if text > 0 && text != seen {
                        seen = text;
                        if let Ok(html) = self.html() {
                            last = html;
                        }
                    }
                }
                Err(e) if halt::is_stopped(&e) => return hand_over(last, e),
                Err(e) if halt::reconnectable(&e) => {}
                Err(e) => return Err(e),
            }
            if Instant::now() >= deadline {
                return Ok((self.html()?, Settled::Forced));
            }
            if !stop.pause(LOOK_AGAIN) {
                return hand_over(last, halt::Stopped.into());
            }
        }
    }

    // The pointer scripts stand beside the wire calls, so a stop ends a click the same way it ends a read.
    fn act<T>(
        &self,
        f: impl FnOnce(&mut Act, &mut dyn View) -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        if self.knocker.aborted() {
            return Err(halt::Stopped.into());
        }
        let mut act = self.act.lock();
        let mut view = self.view.lock();
        f(&mut act, view.as_mut())
    }

    // One attempt on the live socket, and on a reset a fresh one with the same call repeated.
    fn resilient<T>(&self, f: impl Fn(&mut dyn View) -> anyhow::Result<T>) -> anyhow::Result<T> {
        {
            let mut view = self.view.lock();
            match f(view.as_mut()) {
                Ok(value) => return Ok(value),
                // A stop is over, and a protocol fault would only repeat itself.
                Err(e) if !halt::reconnectable(&e) => return Err(e),
                Err(_) => {}
            }
        }
        if self.knocker.aborted() {
            return Err(halt::Stopped.into());
        }
        // The fresh socket replaces the dead one, so the next call does not reconnect again.
        let mut view = self.view.lock();
        *view = self.seat.view(&self.tab, self.knocker.clone())?;
        f(view.as_mut())
    }
}

// A wait cut short answers what it already read; an empty one answers the stop itself.
fn hand_over(last: String, stopped: anyhow::Error) -> anyhow::Result<(String, Settled)> {
    match last.is_empty() {
        true => Err(stopped),
        false => Ok((last, Settled::Forced)),
    }
}
