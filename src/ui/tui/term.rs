// The screen: the alternate screen, the keyboard flags mypi asks for, and giving it all back.
// `DISAMBIGUATE_ESCAPE_CODES` makes the terminal report Esc as `\x1b[27u`, so a bare `\x1b` can only start an escape sequence; focus reporting tells the app whether the reader is still looking.

use anyhow::Result;
use ratatui::crossterm::event::{
    self, DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
    EnableFocusChange, EnableMouseCapture, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags,
    PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::text::Line;

use crate::ui::tui::action::{self, Action};
use crate::ui::tui::zone::TermSize;

// One frame: the rows a page drew, and the hardware cursor when the editor asks for it.
pub struct Canvas {
    pub lines: Vec<Line<'static>>,
    pub cursor: Option<(u16, u16)>,
}

// A picture a page paints itself: the cells are its own, so nothing here knows what protocol carries them.
pub trait Picture {
    fn paint(&mut self, buf: &mut ratatui::buffer::Buffer);
}

impl Canvas {
    // A frame of rows alone, which is what every page but one draws.
    pub fn of(lines: Vec<Line<'static>>, cursor: Option<(u16, u16)>) -> Canvas {
        Canvas { lines, cursor }
    }
}

// What the terminal produced on its own.
pub enum Input {
    // The user did something.
    Action(Action),

    // The window took (`true`) or lost (`false`) focus.
    Focus(bool),

    // The terminal changed size; the loop re-reads it at the top of the round.
    Resize,
}

// The terminal, taken for as long as this value lives.
pub struct Term {
    inner: ratatui::DefaultTerminal,
}

impl Term {
    // Take the screen.
    pub fn enter() -> Result<Term> {
        let inner = ratatui::init();
        let _ = execute!(
            std::io::stdout(),
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
        );
        let _ = execute!(std::io::stdout(), EnableBracketedPaste);
        let _ = execute!(std::io::stdout(), EnableMouseCapture);
        let _ = execute!(std::io::stdout(), EnableFocusChange);
        Ok(Term { inner })
    }

    // How big the terminal is right now.
    pub fn size(&self) -> Result<TermSize> {
        let size = self.inner.size()?;
        Ok(TermSize {
            cols: size.width,
            rows: size.height,
        })
    }

    pub fn draw(&mut self, canvas: Canvas, picture: Option<&mut dyn Picture>) -> Result<()> {
        self.inner.draw(|f| {
            let area = f.area();
            f.render_widget(ratatui::widgets::Paragraph::new(canvas.lines), area);
            if let Some((x, y)) = canvas.cursor {
                f.set_cursor_position((x, y));
            }
            // The picture goes over the rows inside this same frame, so no cell is left for the terminal to blank.
            if let Some(picture) = picture {
                picture.paint(f.buffer_mut());
            }
        })?;
        Ok(())
    }

    // Put text on the system clipboard: the terminal carries it (OSC 52).
    pub fn copy(&self, text: &str) -> Result<()> {
        use std::io::Write;
        let mut out = std::io::stdout();
        out.write_all(super::clipboard::osc52(text).as_bytes())?;
        out.flush()?;
        Ok(())
    }

    // Give the screen back.
    pub fn leave(self) {
        let _ = execute!(std::io::stdout(), DisableFocusChange);
        let _ = execute!(std::io::stdout(), PopKeyboardEnhancementFlags);
        let _ = execute!(std::io::stdout(), DisableMouseCapture);
        let _ = execute!(std::io::stdout(), DisableBracketedPaste);
        ratatui::restore();
    }
}

// The next thing the user did, blocking on the tty; `None` once the terminal is gone.
pub fn read() -> Option<Input> {
    loop {
        match event::read() {
            Ok(event::Event::Key(key)) => {
                if let Some(action) = action::from_key(key) {
                    return Some(Input::Action(action));
                }
            }
            Ok(event::Event::Mouse(mouse)) => {
                if let Some(action) = action::from_mouse(&mouse) {
                    return Some(Input::Action(action));
                }
            }
            Ok(event::Event::Paste(text)) => return Some(Input::Action(action::from_paste(text))),
            Ok(event::Event::FocusGained) => return Some(Input::Focus(true)),
            Ok(event::Event::FocusLost) => return Some(Input::Focus(false)),
            Ok(event::Event::Resize(_, _)) => return Some(Input::Resize),
            Err(_) => return None,
        }
    }
}
