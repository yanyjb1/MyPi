// The virtual mouse: one remembered position per tab, a bowed approach, and a press that lingers.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::{ACTION_TIMEOUT, Key, View, World, quoted};

// How many times a target is scrolled and measured again before its nearest reachable point is taken.
const REACH: usize = 3;

// Where a tab's cursor was last left, so the next approach starts from there rather than a corner.
#[derive(Default)]
pub(crate) struct Act {
    at: Option<(f64, f64)>,
}

// One element's place on the screen, as the page measures it.
struct Spot {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    viewport: (f64, f64),
}

// The measurement, filled with one selector: the element is scrolled into view first, so its box is a place the mouse can reach.
const MEASURE: &str = "(() => { const el = document.querySelector(%SELECTOR%); \
     if (!el) return null; el.scrollIntoView({block: 'center', inline: 'center'}); \
     const r = el.getBoundingClientRect(); \
     return {x: r.left, y: r.top, width: r.width, height: r.height, \
             viewport: [window.innerWidth, window.innerHeight]}; })()";

// The focus check a fill makes before it types: a field that takes text, or nothing.
const FOCUS: &str = "(() => { const el = document.querySelector(%SELECTOR%); \
     if (!el) return 'NOT_FOUND'; el.focus(); \
     return document.activeElement === el ? 'focused' : 'NOT_FOCUSED'; })()";

fn measure(selector: &str, view: &mut dyn View) -> anyhow::Result<Spot> {
    let value = view.eval(&quoted(MEASURE, selector), World::Isolated, ACTION_TIMEOUT)?;
    spot(selector, &value)
}

fn spot(selector: &str, value: &Value) -> anyhow::Result<Spot> {
    if value.is_null() {
        anyhow::bail!("no element matches {selector}");
    }
    let number = |key: &str| value.get(key).and_then(Value::as_f64).unwrap_or(0.0);
    let viewport = value
        .get("viewport")
        .and_then(Value::as_array)
        .map(|pair| {
            (
                pair.first().and_then(Value::as_f64).unwrap_or(0.0),
                pair.get(1).and_then(Value::as_f64).unwrap_or(0.0),
            )
        })
        .unwrap_or((0.0, 0.0));
    Ok(Spot {
        x: number("x"),
        y: number("y"),
        width: number("width"),
        height: number("height"),
        viewport,
    })
}

impl Act {
    // Bring the target into reach, approach it on a slight arc, and press inside its own area rather than on its exact centre.
    pub(crate) fn click(&mut self, selector: &str, view: &mut dyn View) -> anyhow::Result<()> {
        let (x, y) = self.target(selector, view)?;
        self.approach(x, y, view)?;
        pause(50, 120);
        view.press(x, y)
    }

    // `scrollIntoView` can park a box just outside the viewport, so the target is measured again after scrolling rather than clamped from a stale one.
    fn target(&mut self, selector: &str, view: &mut dyn View) -> anyhow::Result<(f64, f64)> {
        for _ in 0..REACH {
            let spot = measure(selector, view)?;
            if spot.width <= 0.0 || spot.height <= 0.0 {
                anyhow::bail!("the element has no area: {selector}");
            }
            let (width, height) = (spot.viewport.0.max(1.0), spot.viewport.1.max(1.0));
            let x = spot.x + spot.width * (0.25 + draw() * 0.5);
            let y = spot.y + spot.height * (0.25 + draw() * 0.5);
            if x >= 0.0 && x <= width && y >= 0.0 && y <= height {
                return Ok((x, y));
            }
            // A point outside the viewport is beyond a mouse's reach: scroll to it and look again.
            let down = ((spot.y + spot.height / 2.0) - height / 2.0).round() as i64;
            view.wheel(width / 2.0, height / 2.0, down)?;
            pause(120, 260);
        }
        let spot = measure(selector, view)?;
        let (width, height) = (spot.viewport.0.max(1.0), spot.viewport.1.max(1.0));
        Ok((
            (spot.x + spot.width / 2.0).clamp(1.0, width - 1.0),
            (spot.y + spot.height / 2.0).clamp(1.0, height - 1.0),
        ))
    }

    // The cursor walks from where it was to the target in a few steps along a small arc, so the movement carries a hand's jitter rather than a jump.
    fn approach(&mut self, x: f64, y: f64, view: &mut dyn View) -> anyhow::Result<()> {
        let (from_x, from_y) = self.at.unwrap_or((draw() * 200.0, draw() * 200.0));
        let steps = 6 + (draw() * 4.0) as usize;
        let bow = (draw() - 0.5) * 0.12;
        for step in 1..=steps {
            let ratio = step as f64 / steps as f64;
            // A quadratic bow perpendicular to the straight line: the arc a wrist makes.
            let bend = bow * ratio * (1.0 - ratio) * 4.0;
            let x_now = from_x + (x - from_x) * ratio - (y - from_y) * bend + (draw() - 0.5) * 1.6;
            let y_now = from_y + (y - from_y) * ratio + (x - from_x) * bend + (draw() - 0.5) * 1.6;
            view.move_to(x_now, y_now)?;
            pause(8, 26);
        }
        self.at = Some((x, y));
        Ok(())
    }

    // The keyboard's own approach: click the field, press it, clear it, and type the value at once.
    pub(crate) fn fill(
        &mut self,
        selector: &str,
        value: &str,
        view: &mut dyn View,
    ) -> anyhow::Result<()> {
        self.click(selector, view)?;
        let state = view.eval(&quoted(FOCUS, selector), World::Isolated, ACTION_TIMEOUT)?;
        match state.as_str().unwrap_or_default() {
            "focused" => {}
            "NOT_FOUND" => anyhow::bail!("no element matches {selector}"),
            _ => anyhow::bail!("the field did not take focus: {selector}"),
        }
        view.key(Key::SelectAll)?;
        pause(20, 60);
        view.insert(value)
    }

    // A menu takes the option whose value or text matches, chosen the way a person chooses it.
    pub(crate) fn select(
        &mut self,
        selector: &str,
        value: &str,
        view: &mut dyn View,
    ) -> anyhow::Result<()> {
        self.click(selector, view)?;
        // The option is found by value, then walked to with the keyboard rather than assigned.
        let script = format!(
            "(() => {{ const el = document.querySelector({selector}); \
             if (!el || !el.options) return -1; \
             const want = {value}; \
             return Array.from(el.options).findIndex(o => o.value === want || o.text.trim() === want); }})()",
            selector = serde_json::to_string(selector)?,
            value = serde_json::to_string(value)?,
        );
        let index = view.eval(&script, World::Isolated, ACTION_TIMEOUT)?;
        let Some(steps) = index.as_i64().filter(|at| *at >= 0) else {
            anyhow::bail!("no option of {selector} matches {value:?}");
        };
        view.key(Key::Home)?;
        for _ in 0..steps {
            view.key(Key::ArrowDown)?;
            pause(30, 90);
        }
        view.key(Key::Enter)
    }
}

// A number in [0, 1) from the clock: enough to keep two clicks from landing on one pixel.
fn draw() -> f64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|since| since.subsec_nanos() as u64)
        .unwrap_or(0);
    let mixed = nanos.wrapping_mul(6_364_136_223_846_793_005) >> 11;
    (mixed % 100_000) as f64 / 100_000.0
}

fn pause(min_ms: u64, max_ms: u64) {
    let span = max_ms.saturating_sub(min_ms);
    let millis = min_ms + (draw() * span as f64) as u64;
    std::thread::sleep(Duration::from_millis(millis));
}