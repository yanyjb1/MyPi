// The virtual mouse: one remembered position per tab, an eased approach, and presses that linger, hover and drag.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::{ACTION_TIMEOUT, Key, View, World, clusters, quoted};

// How many times a target is scrolled and measured again before its nearest reachable point is taken.
const REACH: usize = 3;

// The longest value typed one cluster at a time; anything longer arrives whole.
const TYPED: usize = 50;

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

// The destination as it stands: scrolling to it would move the point a drag took hold of.
const PLACE: &str = "(() => { const el = document.querySelector(%SELECTOR%); \
     if (!el) return null; const r = el.getBoundingClientRect(); \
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

fn place(selector: &str, view: &mut dyn View) -> anyhow::Result<(f64, f64)> {
    let value = view.eval(&quoted(PLACE, selector), World::Isolated, ACTION_TIMEOUT)?;
    let spot = spot(selector, &value)?;
    if spot.width <= 0.0 || spot.height <= 0.0 {
        anyhow::bail!("the element has no area: {selector}");
    }
    let (width, height) = (spot.viewport.0.max(1.0), spot.viewport.1.max(1.0));
    let x = spot.x + spot.width * (0.25 + draw() * 0.5);
    let y = spot.y + spot.height * (0.25 + draw() * 0.5);
    // A pointer cannot leave the viewport, so a destination beyond it is named rather than clamped.
    if x < 0.0 || x > width || y < 0.0 || y > height {
        anyhow::bail!("the drag destination is off screen: {selector}");
    }
    Ok((x, y))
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
    // Bring the target into reach, hover it, and press inside its own area rather than on its exact centre.
    pub(crate) fn click(&mut self, selector: &str, view: &mut dyn View) -> anyhow::Result<()> {
        let (x, y) = self.target(selector, view)?;
        self.approach(x, y, view)?;
        self.press(x, y, 1, view)
    }

    // Two presses at one spot, close enough in time that the browser counts them itself.
    pub(crate) fn double_click(
        &mut self,
        selector: &str,
        view: &mut dyn View,
    ) -> anyhow::Result<()> {
        let (x, y) = self.target(selector, view)?;
        self.approach(x, y, view)?;
        self.press(x, y, 1, view)?;
        pause(60, 120);
        self.press(x, y, 2, view)
    }

    // One press held for a while: a real press does not end in the instant it began.
    fn press(&mut self, x: f64, y: f64, click: u32, view: &mut dyn View) -> anyhow::Result<()> {
        view.hold(x, y, click)?;
        pause(50, 120);
        view.release(x, y, click)?;
        self.at = Some((x, y));
        Ok(())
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

    // The cursor walks along an ease-out curve, quick through the middle and decelerating into the target, and ends with the hover a hand leaves there.
    fn approach(&mut self, x: f64, y: f64, view: &mut dyn View) -> anyhow::Result<()> {
        let (from_x, from_y) = self.at.unwrap_or((draw() * 200.0, draw() * 200.0));
        let steps = 6 + (draw() * 4.0) as usize;
        let bow = (draw() - 0.5) * 0.12;
        // About one arrival in five overshoots, so the correction a hand makes is part of the path.
        let over = match draw() < 0.18 {
            true => {
                let gap = 3.0 + draw() * 5.0;
                let length = ((x - from_x).powi(2) + (y - from_y).powi(2))
                    .sqrt()
                    .max(1.0);
                (gap * (x - from_x) / length, gap * (y - from_y) / length)
            }
            false => (0.0, 0.0),
        };
        for step in 1..=steps {
            let ratio = ease(step as f64 / steps as f64);
            // A quadratic bow perpendicular to the straight line: the arc a wrist makes.
            let bend = bow * ratio * (1.0 - ratio) * 4.0;
            let x_now =
                from_x + (x + over.0 - from_x) * ratio - (y - from_y) * bend + (draw() - 0.5) * 1.6;
            let y_now =
                from_y + (y + over.1 - from_y) * ratio + (x - from_x) * bend + (draw() - 0.5) * 1.6;
            view.move_to(x_now, y_now)?;
            speed(step as f64 / steps as f64);
        }
        // The last move lands exactly and stops: the pointer rests on the target, so its hover style shows.
        view.move_to(x, y)?;
        self.at = Some((x, y));
        pause(80, 250);
        Ok(())
    }

    // The keyboard's own approach: click the field, press it, clear it, and give it the value.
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
        // A long value arrives whole: a reader would wait too long for it to be spelled out.
        match value.chars().count() <= TYPED {
            true => self.type_text(value, view),
            false => view.insert(value),
        }
    }

    // One cluster after another, with the uneven gaps a hand leaves: letters quick, a word boundary slow.
    fn type_text(&mut self, value: &str, view: &mut dyn View) -> anyhow::Result<()> {
        let mut previous: Option<char> = None;
        for cluster in clusters(value) {
            if let Some(last) = previous {
                match (cluster.is_ascii(), last.is_ascii_whitespace()) {
                    (true, true) => pause(90, 200),
                    (true, false) => pause(25, 70),
                    (false, _) => pause(40, 110),
                }
            }
            view.type_char(&cluster)?;
            previous = cluster.chars().next();
        }
        Ok(())
    }

    // Drag from one element to another: take hold, carry it along the same curve, and let go at the destination.
    pub(crate) fn drag(&mut self, from: &str, to: &str, view: &mut dyn View) -> anyhow::Result<()> {
        let (start_x, start_y) = self.target(from, view)?;
        let (end_x, end_y) = place(to, view)?;
        self.approach(start_x, start_y, view)?;
        view.hold(start_x, start_y, 1)?;
        pause(80, 180);
        let steps = 8 + (draw() * 5.0) as usize;
        // A hand that slipped comes back a little before it carries on.
        let slip = match draw() < 0.4 {
            true => 3 + (draw() * (steps - 4) as f64) as usize,
            false => 0,
        };
        for step in 1..=steps {
            let ratio = ease(step as f64 / steps as f64);
            let x_now = start_x + (end_x - start_x) * ratio + (draw() - 0.5) * 1.4;
            let y_now = start_y + (end_y - start_y) * ratio + (draw() - 0.5) * 1.4;
            view.drag_to(x_now, y_now)?;
            speed(step as f64 / steps as f64);
            if step == slip {
                let back = ease((step - 2) as f64 / steps as f64);
                let x_back = start_x + (end_x - start_x) * back;
                let y_back = start_y + (end_y - start_y) * back;
                view.drag_to(x_back, y_back)?;
                pause(20, 45);
            }
        }
        view.drag_to(end_x, end_y)?;
        pause(60, 150);
        view.release(end_x, end_y, 1)?;
        self.at = Some((end_x, end_y));
        Ok(())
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

// The fraction of the walk's distance covered at a given fraction of it: most of the way early, the rest slowly.
fn ease(t: f64) -> f64 {
    1.0 - (1.0 - t) * (1.0 - t)
}

// A hand starts and finishes slow, so the pause between steps grows at either end of the walk.
fn speed(ratio: f64) {
    match ratio {
        at if at < 0.3 || at > 0.75 => pause(20, 40),
        _ => pause(6, 15),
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
