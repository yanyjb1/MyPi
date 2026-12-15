// Headless in-process TUI driver: zero tmux latency, microsecond frame timing, and realistic user event injection.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use anyhow::Result;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::widgets::Paragraph;

use crate::ipc::contract::Frame;
use crate::ipc::endpoint::Endpoint;
use crate::ui::session::Session;
use crate::ui::tui::action::{Action, Key, KeyCode, Mods};
use crate::ui::tui::app::{App, Input, Startup};
use crate::ui::tui::zone::{TermSize, zones};

const BENCH_SIZE: TermSize = TermSize {
    cols: 120,
    rows: 40,
};

pub(crate) struct HeadlessTui {
    session: Arc<Session>,
    app: App,
    term: Terminal<TestBackend>,
    rx: Receiver<Frame>,
    pub attached: Option<i64>,
    pub last_prompt_tokens: u64,
}

impl HeadlessTui {
    // Boot a headless TUI connected to `endpoint` and measure time until its first rendered frame.
    pub fn open(
        endpoint: Endpoint,
        cwd: PathBuf,
        resume_id: Option<i64>,
        model: Option<String>,
    ) -> Result<(Self, u64)> {
        let start = Instant::now();
        let session = Arc::new(Session::open(endpoint, None)?);
        let (tx, rx) = mpsc::channel();
        let reader_session = Arc::clone(&session);
        std::thread::Builder::new()
            .name("bench-tui-rx".to_string())
            .spawn(move || {
                while let Some(frame) = reader_session.next() {
                    if tx.send(frame).is_err() {
                        break;
                    }
                }
            })?;

        let startup = match resume_id {
            Some(id) => Startup::attach(cwd, id, model),
            None => Startup::main(cwd, model),
        };
        let mut term = Terminal::new(TestBackend::new(BENCH_SIZE.cols, BENCH_SIZE.rows))?;
        let mut app = App::boot(Arc::clone(&session), BENCH_SIZE, startup, zones());

        // For resume, wait until `call/init` lands so the first frame reflects the restored transcript.
        if resume_id.is_some() {
            let deadline = Instant::now() + Duration::from_secs(3);
            let mut seen = Vec::new();
            let mut got = false;
            while Instant::now() < deadline {
                match rx.recv_timeout(Duration::from_millis(5)) {
                    Ok(frame) => {
                        let got_init = frame.kind == "call" && frame.name == "init";
                        seen.push(format!("{}/{}", frame.kind, frame.name));
                        app.input(Input::Frame(frame));
                        if got_init {
                            got = true;
                            break;
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {}
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        anyhow::bail!(
                            "resume socket disconnected before call/init (seen={seen:?})"
                        );
                    }
                }
            }
            if !got {
                anyhow::bail!("resume timed out waiting for call/init (seen={seen:?})");
            }
        }
        app.tick();
        draw_frame(&mut app, &mut term);
        let first_us = start.elapsed().as_micros() as u64;

        Ok((
            Self {
                session,
                app,
                term,
                rx,
                attached: resume_id,
                last_prompt_tokens: 0,
            },
            first_us,
        ))
    }

    fn render_frame(&mut self) {
        draw_frame(&mut self.app, &mut self.term);
    }

    // Drain any server frames already queued and return `(turn_closed, http_laps)`.
    pub fn drain_frames(&mut self) -> (bool, usize) {
        let mut turn_closed = false;
        let mut laps = 0usize;
        while let Ok(frame) = self.rx.try_recv() {
            if frame.kind == "post"
                && frame.name == "init"
                && let Some(id) = frame.payload.get("session").and_then(|v| v.as_i64())
            {
                self.attached = Some(id);
            }
            if frame.kind == "stream"
                && let Some(prompt) = frame
                    .payload
                    .get("usage")
                    .and_then(|u| u.get("prompt"))
                    .and_then(|v| v.as_u64())
                && prompt > 0
            {
                self.last_prompt_tokens = prompt;
                laps += 1;
            }
            if frame.kind == "stream"
                && frame.payload.get("ranges").is_some()
                && frame.payload.get("closed").and_then(|v| v.as_bool()) != Some(false)
            {
                turn_closed = true;
            }
            self.app.input(Input::Frame(frame));
        }
        (turn_closed, laps)
    }

    // Send a slash command or user message via key actions and Enter.
    pub fn send_line(&mut self, text: &str) {
        let _ = self.drain_frames();
        self.app.tick();
        // A trailing space closes slash-command completion without pressing Esc (which can double-Esc into TreeZone).
        let line = if text.starts_with('/') {
            format!("{text} ")
        } else {
            text.to_string()
        };
        self.app.input(Input::Action(Action::Paste(line)));
        self.app.tick();
        self.app.input(Input::Action(Action::Key(Key {
            code: KeyCode::Enter,
            mods: Mods::default(),
        })));
        self.app.tick();
        self.render_frame();
        if text.starts_with('/') {
            std::thread::sleep(Duration::from_millis(5));
            let _ = self.drain_frames();
            self.app.tick();
        }
    }

    // Run one prompt turn and wait until its closing structure receipt arrives, returning HTTP lap count.
    pub fn run_turn(&mut self, prompt: &str, timeout: Duration) -> Result<usize> {
        self.send_line(prompt);
        let deadline = Instant::now() + timeout;
        let mut trace = Vec::new();
        let mut laps = 0usize;
        while Instant::now() < deadline {
            let (closed, drained_laps) = self.drain_frames();
            laps += drained_laps;
            if closed {
                self.app.tick();
                self.render_frame();
                return Ok(laps.max(1));
            }
            if let Ok(frame) = self.rx.recv_timeout(Duration::from_millis(10)) {
                if trace.len() < 24 && frame.name != "blocks" && frame.name != "init" {
                    trace.push(format!("{}/{}:{}", frame.kind, frame.name, frame.payload));
                } else if trace.len() < 24 {
                    trace.push(format!("{}/{}", frame.kind, frame.name));
                }
                if frame.kind == "stream"
                    && let Some(prompt) = frame
                        .payload
                        .get("usage")
                        .and_then(|u| u.get("prompt"))
                        .and_then(|v| v.as_u64())
                    && prompt > 0
                {
                    self.last_prompt_tokens = prompt;
                    laps += 1;
                }
                let closed = frame.kind == "stream"
                    && frame.payload.get("ranges").is_some()
                    && frame.payload.get("closed").and_then(|v| v.as_bool()) != Some(false);
                if frame.kind == "post"
                    && frame.name == "init"
                    && let Some(id) = frame.payload.get("session").and_then(|v| v.as_i64())
                {
                    self.attached = Some(id);
                }
                self.app.input(Input::Frame(frame));
                self.app.tick();
                self.render_frame();
                if closed {
                    return Ok(laps.max(1));
                }
            }
        }
        anyhow::bail!(
            "turn timed out after {}s (attached={:?}, laps={laps}, trace={:?})",
            timeout.as_secs(),
            self.attached,
            trace
        )
    }

    // Measure `frames` random scroll/interaction frames (wheel, PgUp/PgDn, Ctrl+O, Ctrl+T).
    pub fn measure_scroll_frames(&mut self, frames: usize, seed: u64) -> Vec<u64> {
        let mut rng = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut next_u64 = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        let mut samples = Vec::with_capacity(frames);
        for _ in 0..frames {
            let _ = self.drain_frames();
            let roll = next_u64() % 20;
            let action = match roll {
                0..=7 => Action::ScrollUp { shift: false },
                8..=14 => Action::ScrollDown { shift: false },
                15 => Action::Key(Key {
                    code: KeyCode::PageUp,
                    mods: Mods::default(),
                }),
                16 => Action::Key(Key {
                    code: KeyCode::PageDown,
                    mods: Mods::default(),
                }),
                17 => Action::Key(Key {
                    code: KeyCode::Char('o'),
                    mods: Mods {
                        ctrl: true,
                        alt: false,
                        shift: false,
                    },
                }),
                18 => Action::Key(Key {
                    code: KeyCode::Char('t'),
                    mods: Mods {
                        ctrl: true,
                        alt: false,
                        shift: false,
                    },
                }),
                _ => Action::Key(Key {
                    code: KeyCode::Char('a'),
                    mods: Mods::default(),
                }),
            };
            let t0 = Instant::now();
            self.app.input(Input::Action(action));
            self.app.tick();
            self.render_frame();
            samples.push(t0.elapsed().as_micros() as u64);
        }
        // Clear any stray typed characters before the next command.
        self.app.input(Input::Action(Action::Key(Key {
            code: KeyCode::Char('u'),
            mods: Mods {
                ctrl: true,
                alt: false,
                shift: false,
            },
        })));
        samples
    }

    // Quit cleanly via `/q` and hang up the socket.
    pub fn quit(mut self) {
        self.send_line("/q");
        self.app.bye();
        self.session.hang_up();
    }
}

// Mirror `Term::draw` on a headless TestBackend so Paragraph layout and buffer diff are timed.
fn draw_frame(app: &mut App, term: &mut Terminal<TestBackend>) {
    let Some(canvas) = app.frame(Instant::now()) else {
        return;
    };
    let picture = app.picture();
    let _ = term.draw(|f| {
        let area = f.area();
        f.render_widget(Paragraph::new(canvas.lines), area);
        if let Some((x, y)) = canvas.cursor {
            f.set_cursor_position((x, y));
        }
        if let Some(picture) = picture {
            picture.paint(f.buffer_mut());
        }
    });
}
