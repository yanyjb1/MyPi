// Headless ratatui TestBackend TUI driver for end-to-end UI behavior assertions.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use anyhow::Result;
use mypi::ipc::contract::Frame;
use mypi::ipc::endpoint::Endpoint;
use mypi::ui::session::Session;
use mypi::ui::tui::action::{Action, Key, KeyCode, Mods};
use mypi::ui::tui::app::{App, Input, Startup};
use mypi::ui::tui::zone::{TermSize, zones};
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::widgets::Paragraph;

const TUI_SIZE: TermSize = TermSize {
    cols: 120,
    rows: 40,
};

pub struct TestTui {
    session: Arc<Session>,
    app: App,
    term: Terminal<TestBackend>,
    rx: Receiver<Frame>,
    pub attached: Option<i64>,
}

impl TestTui {
    pub fn open(endpoint: Endpoint, cwd: PathBuf, resume_id: Option<i64>) -> Result<Self> {
        let session = Arc::new(Session::open(endpoint, None)?);
        let (tx, rx) = mpsc::channel();
        let reader = Arc::clone(&session);
        std::thread::Builder::new()
            .name("it-tui-rx".to_string())
            .spawn(move || {
                while let Some(frame) = reader.next() {
                    if tx.send(frame).is_err() {
                        break;
                    }
                }
            })?;
        let startup = match resume_id {
            Some(id) => Startup::attach(cwd, id, None),
            None => Startup::main(cwd, None),
        };
        let mut term = Terminal::new(TestBackend::new(TUI_SIZE.cols, TUI_SIZE.rows))?;
        let mut app = App::boot(Arc::clone(&session), TUI_SIZE, startup, zones());
        if resume_id.is_some() {
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut got = false;
            while Instant::now() < deadline {
                if let Ok(frame) = rx.recv_timeout(Duration::from_millis(10)) {
                    let is_init = frame.kind == "call" && frame.name == "init";
                    app.input(Input::Frame(frame));
                    if is_init {
                        got = true;
                        break;
                    }
                }
            }
            if !got {
                anyhow::bail!("TestTui resume timed out waiting for call/init");
            }
        }
        app.tick();
        draw(&mut app, &mut term);
        Ok(Self {
            session,
            app,
            term,
            rx,
            attached: resume_id,
        })
    }

    pub fn drain_and_render(&mut self) -> bool {
        let mut closed = false;
        while let Ok(frame) = self.rx.try_recv() {
            if frame.kind == "post"
                && frame.name == "init"
                && let Some(id) = frame.payload.get("session").and_then(|v| v.as_i64())
            {
                self.attached = Some(id);
            }
            if frame.kind == "stream"
                && frame.payload.get("ranges").is_some()
                && frame.payload.get("closed").and_then(|v| v.as_bool()) != Some(false)
            {
                closed = true;
            }
            self.app.input(Input::Frame(frame));
        }
        self.app.tick();
        draw(&mut self.app, &mut self.term);
        closed
    }

    pub fn send_key(&mut self, code: KeyCode, mods: Mods) {
        self.drain_and_render();
        self.app
            .input(Input::Action(Action::Key(Key { code, mods })));
        self.app.tick();
        draw(&mut self.app, &mut self.term);
    }

    pub fn send_line(&mut self, text: &str) {
        self.drain_and_render();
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
        draw(&mut self.app, &mut self.term);
        if text.starts_with('/') {
            std::thread::sleep(Duration::from_millis(30));
            self.drain_and_render();
        }
    }

    pub fn run_turn(&mut self, prompt: &str, timeout: Duration) -> Result<()> {
        self.send_line(prompt);
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            if self.drain_and_render() {
                // Give follow-up frames (usage, blocks) a brief moment to land.
                std::thread::sleep(Duration::from_millis(40));
                self.drain_and_render();
                return Ok(());
            }
            if let Ok(frame) = self.rx.recv_timeout(Duration::from_millis(15)) {
                if frame.kind == "post"
                    && frame.name == "init"
                    && let Some(id) = frame.payload.get("session").and_then(|v| v.as_i64())
                {
                    self.attached = Some(id);
                }
                let closed = frame.kind == "stream"
                    && frame.payload.get("ranges").is_some()
                    && frame.payload.get("closed").and_then(|v| v.as_bool()) != Some(false);
                self.app.input(Input::Frame(frame));
                self.app.tick();
                draw(&mut self.app, &mut self.term);
                if closed {
                    std::thread::sleep(Duration::from_millis(40));
                    self.drain_and_render();
                    return Ok(());
                }
            }
        }
        anyhow::bail!(
            "TestTui run_turn timed out; screen:\n{}",
            self.screen_text()
        )
    }

    pub fn wait_screen_contains(&mut self, needle: &str, timeout: Duration) -> Result<String> {
        let deadline = Instant::now() + timeout;
        while Instant::now() < deadline {
            self.drain_and_render();
            let txt = self.screen_text();
            if txt.contains(needle) {
                return Ok(txt);
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        anyhow::bail!(
            "screen did not contain {needle:?}; screen:\n{}",
            self.screen_text()
        )
    }

    pub fn screen_text(&self) -> String {
        let buf = self.term.backend().buffer();
        let area = buf.area;
        let mut out = String::new();
        for y in 0..area.height {
            let mut row = String::new();
            for x in 0..area.width {
                row.push_str(buf[(x, y)].symbol());
            }
            out.push_str(row.trim_end());
            out.push('\n');
        }
        out
    }

    pub fn quit(mut self) {
        self.send_line("/q");
        self.app.bye();
        self.session.hang_up();
    }
}

fn draw(app: &mut App, term: &mut Terminal<TestBackend>) {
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
