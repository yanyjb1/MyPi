// Headless in-process TUI driver: a real terminal write path, microsecond frame timing, and realistic user event injection.

use std::io::BufWriter;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use anyhow::Result;
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::layout::Rect;
use ratatui::{TerminalOptions, Viewport};

use super::sink::{CountingWriter, terminal_sink};
use super::typer::Typer;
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

const CTRL: Mods = Mods {
    ctrl: true,
    alt: false,
    shift: false,
};

// One scroll pass: per-frame wall and raw CPU (microseconds), plus the terminal bytes the whole pass wrote.
pub(crate) struct FrameRun {
    pub wall_us: Vec<u64>,
    pub cpu_us: Vec<u64>,
    pub bytes: u64,
}

type BenchBackend = CrosstermBackend<BufWriter<CountingWriter>>;

pub(crate) struct HeadlessTui {
    session: Arc<Session>,
    app: App,
    term: Terminal<BenchBackend>,
    bytes_written: Arc<AtomicU64>,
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
        let area = Rect::new(0, 0, BENCH_SIZE.cols, BENCH_SIZE.rows);
        #[cfg(windows)]
        if std::env::var_os("TERM").is_none() {
            // Headless Windows CI has no VT console or TERM, so crossterm would otherwise bypass the writer via legacy WinAPI calls.
            unsafe { std::env::set_var("TERM", "xterm-256color") };
        }
        let bytes_written = Arc::new(AtomicU64::new(0));
        let backend = CrosstermBackend::new(BufWriter::with_capacity(
            64 * 1024,
            CountingWriter::new(
                terminal_sink(BENCH_SIZE.cols, BENCH_SIZE.rows),
                Arc::clone(&bytes_written),
            ),
        ));
        let mut term = Terminal::with_options(
            backend,
            TerminalOptions {
                viewport: Viewport::Fixed(area),
            },
        )?;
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
                bytes_written,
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

    // Cumulative ANSI bytes every frame so far has flushed to the terminal sink.
    pub fn write_bytes(&self) -> u64 {
        self.bytes_written.load(Ordering::Relaxed)
    }

    // Extract session id, prompt token usage, and turn-closing receipt from one incoming server frame.
    fn observe_frame(&mut self, frame: &Frame) -> (bool, usize) {
        if frame.kind == "post"
            && frame.name == "init"
            && let Some(id) = frame.payload.get("session").and_then(|v| v.as_i64())
        {
            self.attached = Some(id);
        }
        let mut laps = 0usize;
        if frame.kind == "stream"
            && let Some(prompt) = frame
                .payload
                .get("usage")
                .and_then(|u| u.get("prompt"))
                .and_then(|v| v.as_u64())
            && prompt > 0
        {
            self.last_prompt_tokens = prompt;
            laps = 1;
        }
        let closed = frame.kind == "stream"
            && frame.payload.get("ranges").is_some()
            && frame.payload.get("closed").and_then(|v| v.as_bool()) != Some(false);
        (closed, laps)
    }

    // Drain any server frames already queued and return `(turn_closed, http_laps)`.
    pub fn drain_frames(&mut self) -> (bool, usize) {
        let mut turn_closed = false;
        let mut laps = 0usize;
        while let Ok(frame) = self.rx.try_recv() {
            let (closed, lap) = self.observe_frame(&frame);
            turn_closed |= closed;
            laps += lap;
            self.app.input(Input::Frame(frame));
        }
        (turn_closed, laps)
    }

    // Paste a line and press Enter without draining responses so callers waiting on a turn never lose its receipt.
    fn submit_line(&mut self, text: &str) {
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
    }

    // Send a slash command or user message via key actions and Enter.
    pub fn send_line(&mut self, text: &str) {
        self.submit_line(text);
        if text.starts_with('/') {
            std::thread::sleep(Duration::from_millis(5));
            let _ = self.drain_frames();
            self.app.tick();
        }
    }

    // Run one prompt turn and wait until its closing structure receipt arrives, returning HTTP lap count.
    pub fn run_turn(
        &mut self,
        prompt: &str,
        timeout: Duration,
        mut typer: Option<&mut Typer>,
        typing_us: &mut Vec<u64>,
    ) -> Result<usize> {
        self.submit_line(prompt);
        let deadline = Instant::now() + timeout;
        let mut trace = Vec::new();
        let mut laps = 0usize;
        let mut streamed_frames = 0usize;
        let mut typed_any = false;
        while Instant::now() < deadline {
            while let Ok(frame) = self.rx.try_recv() {
                if self.handle_turn_frame(
                    frame,
                    &mut trace,
                    &mut laps,
                    &mut streamed_frames,
                    &mut typer,
                    typing_us,
                    &mut typed_any,
                    false,
                ) {
                    return Ok(laps.max(1));
                }
            }
            if let Ok(frame) = self.rx.recv_timeout(Duration::from_millis(10))
                && self.handle_turn_frame(
                    frame,
                    &mut trace,
                    &mut laps,
                    &mut streamed_frames,
                    &mut typer,
                    typing_us,
                    &mut typed_any,
                    true,
                )
            {
                return Ok(laps.max(1));
            }
        }
        anyhow::bail!(
            "turn timed out after {}s (attached={:?}, laps={laps}, trace={:?})",
            timeout.as_secs(),
            self.attached,
            trace
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn handle_turn_frame(
        &mut self,
        frame: Frame,
        trace: &mut Vec<String>,
        laps: &mut usize,
        streamed_frames: &mut usize,
        typer: &mut Option<&mut Typer>,
        typing_us: &mut Vec<u64>,
        typed_any: &mut bool,
        draw_if_idle: bool,
    ) -> bool {
        if trace.len() < 24 && frame.name != "blocks" && frame.name != "init" {
            trace.push(format!("{}/{}:{}", frame.kind, frame.name, frame.payload));
        } else if trace.len() < 24 {
            trace.push(format!("{}/{}", frame.kind, frame.name));
        }
        let (closed, lap) = self.observe_frame(&frame);
        *laps += lap;
        self.app.input(Input::Frame(frame));
        *streamed_frames += 1;
        if closed {
            if *typed_any {
                self.clear_draft();
            }
            self.app.tick();
            self.render_frame();
            return true;
        }
        if *streamed_frames % 8 == 0
            && let Some(t) = typer.as_deref_mut()
        {
            let (us, _) = self.timed_frame(t.next_action());
            typing_us.push(us);
            *typed_any = true;
        } else if draw_if_idle {
            self.app.tick();
            self.render_frame();
        }
        false
    }

    // One scroll/interaction frame: wheel, page keys, or a stray inert key. Never a fold key, so the sample stays pure scroll.
    fn scroll_action(next_u64: &mut impl FnMut() -> u64) -> Action {
        match next_u64() % 20 {
            0..=8 => Action::ScrollUp { shift: false },
            9..=15 => Action::ScrollDown { shift: false },
            16 => Action::Key(Key {
                code: KeyCode::PageUp,
                mods: Mods::default(),
            }),
            17 => Action::Key(Key {
                code: KeyCode::PageDown,
                mods: Mods::default(),
            }),
            _ => Action::Key(Key {
                code: KeyCode::Char('a'),
                mods: Mods::default(),
            }),
        }
    }

    // Drive one action, settle the app, redraw, and time the frame; also report the raw CPU this thread burned on it.
    fn timed_frame(&mut self, action: Action) -> (u64, u64) {
        let cpu0 = crate::bench::metrics::thread_cpu_us();
        let t0 = Instant::now();
        self.app.input(Input::Action(action));
        self.app.tick();
        self.render_frame();
        let us = t0.elapsed().as_micros() as u64;
        let cpu1 = crate::bench::metrics::thread_cpu_us();
        let cpu_us = match (cpu0, cpu1) {
            (Some(a), Some(b)) => b.saturating_sub(a),
            _ => us,
        };
        (us, cpu_us)
    }

    // Measure `frames` pure scroll frames: wall and raw CPU per frame, plus the terminal bytes they wrote in total.
    pub fn measure_scroll(&mut self, frames: usize, seed: u64) -> FrameRun {
        let mut rng = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut next_u64 = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            rng
        };
        let before = self.write_bytes();
        let mut wall_us = Vec::with_capacity(frames);
        let mut cpu_us = Vec::with_capacity(frames);
        for _ in 0..frames {
            let _ = self.drain_frames();
            let action = Self::scroll_action(&mut next_u64);
            let (us, cus) = self.timed_frame(action);
            wall_us.push(us);
            cpu_us.push(cus);
        }
        let after = self.write_bytes();
        self.clear_typed();
        FrameRun {
            wall_us,
            cpu_us,
            bytes: after.saturating_sub(before),
        }
    }

    // Measure the Ctrl+O / Ctrl+T fold toggles, one frame each, kept apart from the pure scroll so neither pollutes the other.
    pub fn measure_reflow(&mut self, frames: usize) -> Vec<u64> {
        let mut out = Vec::with_capacity(frames);
        for i in 0..frames {
            let _ = self.drain_frames();
            let code = if i % 2 == 0 { 'o' } else { 't' };
            let action = Action::Key(Key {
                code: KeyCode::Char(code),
                mods: CTRL,
            });
            let (us, _) = self.timed_frame(action);
            out.push(us);
        }
        self.clear_typed();
        out
    }

    // Fire continuous zero-gap random editor actions for `duration` after the heaviest session settles.
    pub fn measure_typing_burst(&mut self, duration: Duration, seed: u64) -> Vec<u64> {
        let mut typer = Typer::new(seed);
        let mut out = Vec::with_capacity(4096);
        let deadline = Instant::now() + duration;
        while Instant::now() < deadline {
            let _ = self.drain_frames();
            let (us, _) = self.timed_frame(typer.next_action());
            out.push(us);
        }
        self.clear_draft();
        out
    }

    // Sweep across narrow/wide/tall terminal sizes to time real window-drag relayout and full-screen diff writes.
    pub fn measure_resize(&mut self, steps: usize) -> (Vec<u64>, u64) {
        const SIZES: [(u16, u16); 12] = [
            (100, 36),
            (80, 30),
            (60, 24),
            (72, 28),
            (96, 34),
            (140, 44),
            (160, 50),
            (120, 40),
            (68, 26),
            (110, 38),
            (150, 46),
            (84, 32),
        ];
        let before = self.write_bytes();
        let mut out = Vec::with_capacity(steps);
        for i in 0..steps {
            let _ = self.drain_frames();
            let (cols, rows) = SIZES[i % SIZES.len()];
            let t0 = Instant::now();
            let _ = self.term.resize(Rect::new(0, 0, cols, rows));
            self.app.input(Input::Local(Frame::new(
                "local",
                "resized",
                serde_json::json!({ "cols": cols, "rows": rows }),
            )));
            self.app.tick();
            self.render_frame();
            out.push(t0.elapsed().as_micros() as u64);
        }
        let after = self.write_bytes();
        // Restore default bench viewport so any subsequent pass starts clean.
        let _ = self
            .term
            .resize(Rect::new(0, 0, BENCH_SIZE.cols, BENCH_SIZE.rows));
        self.app.input(Input::Local(Frame::new(
            "local",
            "resized",
            serde_json::json!({ "cols": BENCH_SIZE.cols, "rows": BENCH_SIZE.rows }),
        )));
        self.app.tick();
        (out, after.saturating_sub(before))
    }

    // Paste one non-empty char then Ctrl+C so ClearInput always wipes any multiline draft without triggering quit.
    fn clear_draft(&mut self) {
        self.app
            .input(Input::Action(Action::Paste("x".to_string())));
        self.app.input(Input::Action(Action::Key(Key {
            code: KeyCode::Char('c'),
            mods: CTRL,
        })));
    }

    fn clear_typed(&mut self) {
        self.app.input(Input::Action(Action::Key(Key {
            code: KeyCode::Char('u'),
            mods: CTRL,
        })));
    }

    // Quit cleanly via `/q` and hang up the socket.
    pub fn quit(mut self) {
        self.send_line("/q");
        self.app.bye();
        self.session.hang_up();
    }
}

// Mirror `Term::draw` on the real CrosstermBackend so Paragraph layout, buffer diff, ANSI dedup, and buffered terminal writes are all timed.
fn draw_frame(app: &mut App, term: &mut Terminal<BenchBackend>) {
    let Some(canvas) = app.frame(Instant::now()) else {
        return;
    };
    let picture = app.picture();
    let _ = term.draw(|f| {
        let area = f.area();
        f.render_widget(ratatui::widgets::Paragraph::new(canvas.lines), area);
        if let Some((x, y)) = canvas.cursor {
            f.set_cursor_position((x, y));
        }
        if let Some(picture) = picture {
            picture.paint(f.buffer_mut());
        }
    });
}
