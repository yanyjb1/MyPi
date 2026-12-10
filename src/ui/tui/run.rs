// Take the terminal, run the frame loop, give it back.

use std::sync::Arc;
use std::time::Instant;

use anyhow::Result;
use serde_json::json;

use crate::ui::session::Session;
use crate::ui::tui::app::{self, Input};
use crate::ui::tui::term;
use crate::ui::tui::wake::{Bell, Woke};
use crate::ui::tui::zone::Frame;

// The loop owns the terminal; the app owns the session.
// One round: the size, the side effects, a draw when the showing zone's rows changed or an animation fell due, then a sleep until a door rings.
pub fn run(session: Arc<Session>, startup: app::Startup) -> Result<()> {
    let mut term = term::Term::enter()?;
    let size = term.size()?;
    let mut app = app::App::boot(
        Arc::clone(&session),
        size,
        startup,
        crate::ui::tui::zone::zones(),
    );
    let bell = Bell::open(session)?;
    let mut last = size;
    let mut killed = None;

    loop {
        // The size is read every round, so a resize seen among last round's wakes lands before this draw.
        let now = term.size()?;
        if now != last {
            last = now;
            app.input(Input::Local(Frame::new(
                "local",
                "resized",
                json!({"cols": now.cols, "rows": now.rows}),
            )));
        }

        app.tick();

        // A failed draw means the terminal is gone; the exit path below still runs.
        if let Some(canvas) = app.frame(Instant::now())
            && term.draw(canvas, app.picture()).is_err()
        {
            break;
        }
        if app.finished() || killed.is_some() {
            break;
        }

        // What the frame put on the clipboard leaves between draws, never inside one.
        for text in app.take_copy() {
            let _ = term.copy(&text);
        }

        // Sleep until a door rings or the next animation frame falls due; nothing else turns the loop.
        for woke in bell.wait(app.wait()) {
            match woke {
                Woke::Stop(signal) => killed = Some(signal),
                Woke::Frame(frame) => app.input(Input::Frame(frame)),
                Woke::Input(term::Input::Action(action)) => app.input(Input::Action(action)),
                Woke::Input(term::Input::Focus(gained)) => app.input(Input::Local(Frame::new(
                    "local",
                    "focus",
                    json!({"gained": gained}),
                ))),
                Woke::Input(term::Input::Resize) => {}
            }
        }
    }

    app.bye();
    term.leave();
    if let Some(signal) = killed {
        std::process::exit(128 + signal);
    }
    Ok(())
}
