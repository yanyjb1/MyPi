// The virtual mouse: one remembered position per tab, an eased approach, segmented scrolling, and presses that linger, hover and drag.

use std::cell::Cell;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::{ACTION_TIMEOUT, Key, View, World, clusters, quoted};

// How many times a target is scrolled and measured again before falling back to `scrollIntoView`.
const REACH: usize = 4;

// The longest value typed one cluster at a time; anything longer arrives as a paste after a brief pause.
const TYPED: usize = 50;

// Where a tab's cursor was last left, and whether the page just navigated so the first action pauses naturally.
#[derive(Default)]
pub(crate) struct Act {
    at: Option<(f64, f64)>,
    navigated: bool,
}

// One element's place on the screen, as the page measures it.
struct Spot {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    viewport: (f64, f64),
}

// Last-resort scrollIntoView measurement when wheel scrolling cannot reach a nested overflow container.
const SCROLL_INTO_VIEW: &str = "(() => { const el = document.querySelector(%SELECTOR%); \
     if (!el) return null; el.scrollIntoView({block: 'center', inline: 'center'}); \
     const r = el.getBoundingClientRect(); \
     return {x: r.left, y: r.top, width: r.width, height: r.height, \
             viewport: [window.innerWidth, window.innerHeight]}; })()";

// The element's current box without jumping the viewport.
const PLACE: &str = "(() => { const el = document.querySelector(%SELECTOR%); \
     if (!el) return null; const r = el.getBoundingClientRect(); \
     return {x: r.left, y: r.top, width: r.width, height: r.height, \
             viewport: [window.innerWidth, window.innerHeight]}; })()";

// The focus and content check a fill makes before it types: avoids unnecessary Ctrl+A on empty fields.
const FOCUS: &str = "(() => { const el = document.querySelector(%SELECTOR%); \
     if (!el) return 'NOT_FOUND'; el.focus(); \
     if (document.activeElement !== el) return 'NOT_FOCUSED'; \
     const text = typeof el.value === 'string' ? el.value : (el.textContent || ''); \
     return text.length > 0 ? 'focused:nonempty' : 'focused:empty'; })()";

fn measure(selector: &str, view: &mut dyn View) -> anyhow::Result<Spot> {
    let value = view.eval(&quoted(PLACE, selector), World::Isolated, ACTION_TIMEOUT)?;
    spot(selector, &value)
}

fn measure_scroll_into_view(selector: &str, view: &mut dyn View) -> anyhow::Result<Spot> {
    let value = view.eval(
        &quoted(SCROLL_INTO_VIEW, selector),
        World::Isolated,
        ACTION_TIMEOUT,
    )?;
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
    pub(crate) fn mark_navigated(&mut self) {
        self.navigated = true;
    }

    fn settle_reaction(&mut self) {
        if self.navigated {
            self.navigated = false;
            pause(300, 750);
        }
    }

    // Bring the target into reach, hover it, and press inside its own area rather than on its exact centre.
    pub(crate) fn click(&mut self, selector: &str, view: &mut dyn View) -> anyhow::Result<()> {
        self.settle_reaction();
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
        self.settle_reaction();
        let (x, y) = self.target(selector, view)?;
        self.approach(x, y, view)?;
        self.press(x, y, 1, view)?;
        pause(60, 120);
        self.press(x, y, 2, view)
    }

    // Scroll in small wheel ticks from the current pointer location rather than one instant jump.
    pub(crate) fn scroll(&mut self, pixels: i64, view: &mut dyn View) -> anyhow::Result<()> {
        self.settle_reaction();
        if pixels == 0 {
            return Ok(());
        }
        let (x, y) = match self.at {
            Some(pos) => pos,
            None => {
                let size = view.eval(
                    "[window.innerWidth, window.innerHeight]",
                    World::Isolated,
                    ACTION_TIMEOUT,
                )?;
                let width = size
                    .get(0)
                    .and_then(Value::as_f64)
                    .unwrap_or(1000.0)
                    .max(1.0);
                let height = size
                    .get(1)
                    .and_then(Value::as_f64)
                    .unwrap_or(700.0)
                    .max(1.0);
                let pos = (
                    width * (0.25 + draw() * 0.5),
                    height * (0.25 + draw() * 0.5),
                );
                self.at = Some(pos);
                pos
            }
        };
        let sign = pixels.signum();
        let mut remaining = pixels.abs();
        let mut ticks = 0usize;
        while remaining > 0 {
            let step = (75 + (draw() * 75.0) as i64).min(remaining);
            view.wheel(x, y, sign * step)?;
            remaining -= step;
            ticks += 1;
            if remaining > 0 {
                if ticks == 1 || remaining <= 120 {
                    pause(35, 75);
                } else {
                    pause(18, 50);
                }
            }
        }
        Ok(())
    }

    // One press held for a while: a real press does not end in the instant it began.
    fn press(&mut self, x: f64, y: f64, click: u32, view: &mut dyn View) -> anyhow::Result<()> {
        view.hold(x, y, click)?;
        pause(50, 120);
        view.release(x, y, click)?;
        self.at = Some((x, y));
        Ok(())
    }

    // Measure first without jumping; if off-screen, wheel-scroll toward it before falling back to `scrollIntoView`.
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
            // Scroll with the wheel in natural segments rather than jumping directly via JS.
            let down = ((spot.y + spot.height / 2.0) - height / 2.0).round() as i64;
            if down == 0 {
                break;
            }
            self.scroll(down.clamp(-1400, 1400), view)?;
            pause(120, 240);
        }
        let spot = measure_scroll_into_view(selector, view)?;
        let (width, height) = (spot.viewport.0.max(1.0), spot.viewport.1.max(1.0));
        Ok((
            (spot.x + spot.width / 2.0).clamp(1.0, width - 1.0),
            (spot.y + spot.height / 2.0).clamp(1.0, height - 1.0),
        ))
    }

    // The cursor walks along an ease-out curve with distance-scaled steps and ends with a brief hover.
    fn approach(&mut self, x: f64, y: f64, view: &mut dyn View) -> anyhow::Result<()> {
        let (from_x, from_y) = self
            .at
            .unwrap_or((100.0 + draw() * 300.0, 100.0 + draw() * 250.0));
        let dist = ((x - from_x).powi(2) + (y - from_y).powi(2)).sqrt();
        let steps = ((dist / 32.0).round() as usize).clamp(8, 30) + (draw() * 3.0) as usize;
        let bow = (draw() - 0.5) * 0.12;
        // About one arrival in five overshoots, so the correction a hand makes is part of the path.
        let over = match draw() < 0.18 {
            true => {
                let gap = 3.0 + draw() * 5.0;
                let length = dist.max(1.0);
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
        pause(80, 220);
        Ok(())
    }

    // The keyboard's own approach: click the field, clear it only if non-empty, and give it the value.
    pub(crate) fn fill(
        &mut self,
        selector: &str,
        value: &str,
        view: &mut dyn View,
    ) -> anyhow::Result<()> {
        self.click(selector, view)?;
        let state = view.eval(&quoted(FOCUS, selector), World::Isolated, ACTION_TIMEOUT)?;
        let nonempty = match state.as_str().unwrap_or_default() {
            "focused:empty" => false,
            "focused:nonempty" => true,
            "NOT_FOUND" => anyhow::bail!("no element matches {selector}"),
            _ => anyhow::bail!("the field did not take focus: {selector}"),
        };
        if nonempty {
            view.key(Key::SelectAll)?;
            pause(40, 100);
            view.key(Key::Backspace)?;
            pause(50, 120);
        }
        // A long value arrives as a paste after a brief hesitation; shorter values are typed character by character.
        match value.chars().count() <= TYPED {
            true => self.type_text(value, view),
            false => {
                pause(120, 260);
                view.insert(value)
            }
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
        self.settle_reaction();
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

// Key press dwell time in milliseconds between keyDown and keyUp.
pub(crate) fn key_dwell_ms() -> u64 {
    25 + (draw() * 40.0) as u64
}

// Thread-local xorshift64 PRNG seeded from clock nanos so consecutive draws stay smoothly distributed.
fn draw() -> f64 {
    thread_local! {
        static STATE: Cell<u64> = Cell::new(0);
    }
    STATE.with(|cell| {
        let mut x = cell.get();
        if x == 0 {
            let nanos = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|since| since.as_nanos() as u64)
                .unwrap_or(0x9e37_79b9_7f4a_7c15);
            x = nanos ^ (&x as *const u64 as u64) ^ 0x9e37_79b9_7f4a_7c15;
            if x == 0 {
                x = 1;
            }
        }
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        cell.set(x);
        ((x >> 11) as f64) / ((1u64 << 53) as f64)
    })
}

fn pause(min_ms: u64, max_ms: u64) {
    let span = max_ms.saturating_sub(min_ms);
    let millis = min_ms + (draw() * span as f64) as u64;
    std::thread::sleep(Duration::from_millis(millis));
}
