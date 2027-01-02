// Headless in-process TUI driver: a real terminal write path, microsecond frame timing, and realistic user event injection.

use std::io::{self, BufWriter, Write};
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
            CountingWriter::new(terminal_sink(), Arc::clone(&bytes_written)),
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
                if trace.len() < 24 && frame.name != "blocks" && frame.name != "init" {
                    trace.push(format!("{}/{}:{}", frame.kind, frame.name, frame.payload));
                } else if trace.len() < 24 {
                    trace.push(format!("{}/{}", frame.kind, frame.name));
                }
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
                let closed = frame.kind == "stream"
                    && frame.payload.get("ranges").is_some()
                    && frame.payload.get("closed").and_then(|v| v.as_bool()) != Some(false);
                self.app.input(Input::Frame(frame));
                streamed_frames += 1;
                if closed {
                    if typed_any {
                        self.clear_draft();
                    }
                    self.app.tick();
                    self.render_frame();
                    return Ok(laps.max(1));
                }
                if streamed_frames % 8 == 0
                    && let Some(t) = typer.as_deref_mut()
                {
                    let (us, _) = self.timed_frame(t.next_action());
                    typing_us.push(us);
                    typed_any = true;
                }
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
                streamed_frames += 1;
                if closed {
                    if typed_any {
                        self.clear_draft();
                    }
                    self.app.tick();
                    self.render_frame();
                    return Ok(laps.max(1));
                }
                if streamed_frames % 8 == 0
                    && let Some(t) = typer.as_deref_mut()
                {
                    let (us, _) = self.timed_frame(t.next_action());
                    typing_us.push(us);
                    typed_any = true;
                } else {
                    self.app.tick();
                    self.render_frame();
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

// Counts bytes flushed by CrosstermBackend into a real pty (unix) or a kernel pipe (windows).
struct CountingWriter {
    out: Box<dyn Write + Send>,
    bytes: Arc<AtomicU64>,
}

impl CountingWriter {
    fn new(out: Box<dyn Write + Send>, bytes: Arc<AtomicU64>) -> Self {
        Self { out, bytes }
    }
}

impl Write for CountingWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.out.write(buf)?;
        self.bytes.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.out.flush()
    }
}

fn terminal_sink() -> Box<dyn Write + Send> {
    #[cfg(unix)]
    {
        Box::new(unix::PtyWriter::open())
    }
    #[cfg(target_os = "windows")]
    {
        windows::PipeWriter::open()
            .map(|w| Box::new(w) as Box<dyn Write + Send>)
            .unwrap_or_else(|| Box::new(io::sink()))
    }
    #[cfg(not(any(unix, target_os = "windows")))]
    {
        Box::new(io::sink())
    }
}

// Kernel pipe plus a sleeping drain thread on Windows so frame writes exercise real kernel I/O instead of io::sink().
#[cfg(target_os = "windows")]
mod windows {
    use std::ffi::c_void;
    use std::fs::File;
    use std::io::{self, Read, Write};
    use std::os::windows::io::FromRawHandle;

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreatePipe(
            read_pipe: *mut isize,
            write_pipe: *mut isize,
            lp_pipe_attributes: *const c_void,
            n_size: u32,
        ) -> i32;
    }

    pub(super) struct PipeWriter {
        write: File,
        _drain: Option<std::thread::JoinHandle<()>>,
    }

    impl PipeWriter {
        pub(super) fn open() -> Option<Self> {
            let mut read_raw: isize = 0;
            let mut write_raw: isize = 0;
            let ok = unsafe { CreatePipe(&mut read_raw, &mut write_raw, std::ptr::null(), 65_536) };
            if ok == 0 {
                return None;
            }
            let mut read = unsafe { File::from_raw_handle(read_raw as *mut c_void) };
            let write = unsafe { File::from_raw_handle(write_raw as *mut c_void) };
            let drain = std::thread::Builder::new()
                .name("bench-pipe-drain".to_string())
                .spawn(move || {
                    let mut buf = [0u8; 8192];
                    loop {
                        match read.read(&mut buf) {
                            Ok(0) => break,
                            Ok(_) => {}
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                            Err(_) => break,
                        }
                    }
                })
                .ok()?;
            Some(Self {
                write,
                _drain: Some(drain),
            })
        }
    }

    impl Write for PipeWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.write.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.write.flush()
        }
    }
}

// The writing end of a pseudo terminal: a drain thread reads the master so a write never blocks, and every byte travels the kernel line discipline a real terminal applies.
#[cfg(unix)]
mod unix {
    use std::fs::File;
    use std::io::{self, Read, Write};
    #[cfg(not(target_os = "android"))]
    use std::os::unix::io::FromRawFd;

    #[cfg(not(target_os = "android"))]
    #[repr(C)]
    struct Winsize {
        ws_row: u16,
        ws_col: u16,
        ws_xpixel: u16,
        ws_ypixel: u16,
    }

    // openpty lives in libutil on Linux/FreeBSD and in libSystem on Apple; Android API 21 lacks both libutil and openpty, so it falls back to /dev/null.
    #[cfg(any(target_os = "linux", target_os = "freebsd"))]
    #[link(name = "util")]
    unsafe extern "C" {
        fn openpty(
            amaster: *mut i32,
            aslave: *mut i32,
            name: *mut i8,
            termp: *const core::ffi::c_void,
            winp: *const Winsize,
        ) -> i32;
    }
    #[cfg(all(
        unix,
        not(any(target_os = "linux", target_os = "freebsd", target_os = "android"))
    ))]
    unsafe extern "C" {
        fn openpty(
            amaster: *mut i32,
            aslave: *mut i32,
            name: *mut i8,
            termp: *const core::ffi::c_void,
            winp: *const Winsize,
        ) -> i32;
    }

    pub(super) struct PtyWriter {
        slave: File,
        // The master stays open for the writer's lifetime so the peer never sees a hangup.
        _master: Option<File>,
        _drain: Option<std::thread::JoinHandle<()>>,
    }

    impl PtyWriter {
        pub(super) fn open() -> Self {
            match open_pty() {
                Some((master, slave)) => {
                    let drain = spawn_drain(&master);
                    Self {
                        slave,
                        _master: Some(master),
                        _drain: drain,
                    }
                }
                None => Self::null(),
            }
        }

        fn null() -> Self {
            let devnull = File::options()
                .write(true)
                .open("/dev/null")
                .expect("/dev/null is always writable");
            Self {
                slave: devnull,
                _master: None,
                _drain: None,
            }
        }
    }

    impl Write for PtyWriter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.slave.write(buf)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.slave.flush()
        }
    }

    #[cfg(target_os = "android")]
    fn open_pty() -> Option<(File, File)> {
        None
    }

    #[cfg(not(target_os = "android"))]
    fn open_pty() -> Option<(File, File)> {
        let ws = Winsize {
            ws_row: super::BENCH_SIZE.rows,
            ws_col: super::BENCH_SIZE.cols,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        let mut master: i32 = -1;
        let mut slave: i32 = -1;
        let rc = unsafe {
            openpty(
                &mut master,
                &mut slave,
                std::ptr::null_mut(),
                std::ptr::null(),
                &ws,
            )
        };
        if rc != 0 {
            return None;
        }
        let master = unsafe { File::from_raw_fd(master) };
        let slave = unsafe { File::from_raw_fd(slave) };
        Some((master, slave))
    }

    // The drain blocks on read: it sleeps until the slave writes and burns no CPU, so the worker's own CPU figure stays clean.
    fn spawn_drain(master: &File) -> Option<std::thread::JoinHandle<()>> {
        let mut read_end = master.try_clone().ok()?;
        std::thread::Builder::new()
            .name("bench-pty-drain".to_string())
            .spawn(move || {
                let mut buf = [0u8; 8192];
                loop {
                    match read_end.read(&mut buf) {
                        Ok(0) => break,
                        Ok(_) => {}
                        Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                        Err(_) => break,
                    }
                }
            })
            .ok()
    }
}
