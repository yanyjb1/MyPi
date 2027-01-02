// The registry: one slot per session, and the only way a turn starts.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;

use anyhow::{Context, Result, bail};

use super::change::{self, Change};
use super::handle::Handle;
use super::mailbox::Letter;
use super::settings::Settings;
use crate::server::agent::contract::live::{Element, Event, Stream};
use crate::server::agent::r#loop::job;
use crate::server::agent::r#loop::pen;
use crate::server::agent::r#loop::turn;
use crate::server::agent::r#loop::turn::cycle::Mode;
use crate::server::agent::request::contract::Ask;
use crate::server::agent::tools::contract::call::{Batch, Cwd};
use crate::server::agent::tools::contract::env::{Aliases, Defaults};
use crate::server::agent::tools::contract::view::Source;
use crate::server::config::{
    KEY_CONFIG_SERVER_AGENT_SUBAGENT_MAX_TOOL_CALLS, KEY_CONFIG_SERVER_AGENT_SUBAGENT_TIMEOUT_SECS,
    KEY_CONFIG_SERVER_AGENT_TOOLS_ALIASES, KEY_CONFIG_SERVER_AGENT_TOOLS_AUDIT_YOURSELF,
    KEY_CONFIG_SERVER_AGENT_TOOLS_FS_LANG_SUPPORT, KEY_CONFIG_SERVER_AGENT_TOOLS_GREP_DEEP_MAX,
    KEY_CONFIG_SERVER_AGENT_TOOLS_GREP_FOLD_MAX, KEY_CONFIG_SERVER_AGENT_TOOLS_OUTPUT_MAX_BYTES,
    KEY_CONFIG_SERVER_AGENT_TOOLS_OUTPUT_MAX_LINES, KEY_CONFIG_SERVER_AGENT_TOOLS_SHELL_TIMEOUT,
};
#[cfg(feature = "browser")]
use crate::server::config::{
    KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_BIN, KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_EXTRA_ARGS,
    KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_IDLE_SECS,
    KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_PROFILE_DIR,
};
use crate::server::storage::{ReadPool, Writer};

// What a caller needs to open one session. The caller resolves the profile or the session's meta row; the loop never reads either.
#[derive(Debug, Clone)]
pub struct Birth {
    pub session: i64,
    pub provider: String,
    pub model: String,
    pub system: String,
    // The session's tool names; manuals are built once, from `registry::roster`.
    pub tools: Vec<String>,
    // The request prefix's tool section: built when the session is booked, never rebuilt.
    pub manuals: Arc<Vec<crate::server::agent::contract::message::ToolDef>>,
    // The compaction instruction template; `{{focus}}` marks where the focus goes.
    pub compact: String,
    // How hard this session's laps ask the model to think; a child inherits it.
    pub effort: crate::server::config::Effort,
    // Effective sampling parameters for this session; empty leaves all fields off the wire.
    pub sampling: crate::server::config::Sampling,
    // Prompt token threshold for automatic compaction after a normal turn finishes.
    pub auto_compact: Option<u64>,
    // Whether this session's model takes image parts on the wire.
    pub vision: bool,
    pub meta: Option<i64>,
    // The launch directory the front end handed `init`; a change door never writes it.
    pub cwd: PathBuf,
}

// A message for one session.
#[derive(Debug, Clone)]
pub enum Message {
    Submit {
        prefix: Option<String>,
        text: String,
        suffix: Option<String>,
    },
    Compact {
        retention: Option<Retention>,
        focus: Option<String>,
    },
}

pub use crate::server::agent::contract::types::Retention;

// The loop object. One per process; every session hangs off it.
#[derive(Clone)]
pub struct Loop {
    inner: Arc<Inner>,
}

pub(crate) struct Inner {
    pub(crate) writer: Writer,
    pub(crate) reader: ReadPool,
    pub(crate) settings: Settings,
    pub(crate) out: Sender<Event>,
    pub(crate) ask: Arc<dyn Ask>,
    pub(crate) batch: Arc<dyn Batch>,
    pub(crate) source: Arc<super::source::Db>,
    pub(crate) slots: Arc<super::jobs::Slots>,
    // What every session's tool side starts from.
    pub(crate) defaults: Arc<Defaults>,
    // Whether each model takes image parts on the wire: address → vision, read once.
    pub(crate) visions: std::collections::BTreeMap<String, bool>,
    // One sub-session's deadline; `task` never borrows kairos' numbers.
    pub(crate) task_timeout: std::time::Duration,
}

impl Inner {
    pub(crate) fn emit(&self, session: i64, element: Element) {
        let _ = self.out.send(Event { session, element });
    }
}

impl Loop {
    pub fn new(
        writer: Writer,
        pool: ReadPool,
        settings: Settings,
        ask: Arc<dyn Ask>,
        out: Sender<Event>,
        cfg: &crate::server::config::Config,
        auditor: Option<Arc<dyn crate::server::agent::tools::contract::audit::Auditor>>,
    ) -> anyhow::Result<Self> {
        let export = Arc::new(super::export::Files::new(
            pool.clone(),
            crate::platform::env::temp_dir().join("mypi"),
        ));
        let limits = crate::server::agent::tools::contract::env::Limits {
            lines: count(cfg.get(KEY_CONFIG_SERVER_AGENT_TOOLS_OUTPUT_MAX_LINES)),
            bytes: count(cfg.get(KEY_CONFIG_SERVER_AGENT_TOOLS_OUTPUT_MAX_BYTES)),
        };
        let grep = crate::server::agent::tools::contract::env::GrepLimits {
            deep: count(cfg.get(KEY_CONFIG_SERVER_AGENT_TOOLS_GREP_DEEP_MAX)),
            fold: count(cfg.get(KEY_CONFIG_SERVER_AGENT_TOOLS_GREP_FOLD_MAX)),
        };
        let global_root = cfg
            .paths()
            .global_root()
            .map(|root| root.to_path_buf())
            .unwrap_or_default();
        let slots = super::jobs::Slots::new();
        let factory = job::Factory::new(super::jobs::values(cfg, pool.clone()), slots.clone());
        let source = super::source::Db::new(pool.clone(), global_root.join("mcp.json"), factory);
        let mut models = std::collections::BTreeMap::new();
        let mut visions = std::collections::BTreeMap::new();
        for (provider, entry) in cfg.models() {
            let address = format!("{provider}:{}", entry.id);
            visions.insert(address.clone(), entry.vision);
            models.insert(
                address,
                crate::server::agent::tools::contract::env::ModelFacts {
                    name: entry.display_name().to_string(),
                    subagent: entry.subagent,
                },
            );
        }
        let defaults = Defaults {
            limits,
            grep,
            shell: crate::server::agent::tools::contract::env::ShellEnv {
                timeout: count_secs(cfg.get(KEY_CONFIG_SERVER_AGENT_TOOLS_SHELL_TIMEOUT)),
                backend: cfg.shell()?,
                hidden_env: Arc::from(cfg.secret_env_vars()),
            },
            aliases: cfg
                .get(KEY_CONFIG_SERVER_AGENT_TOOLS_ALIASES)
                .iter()
                .filter_map(|entry| crate::server::config::split_alias(entry).ok())
                .collect(),
            models,
            default_budget: cfg
                .get(KEY_CONFIG_SERVER_AGENT_SUBAGENT_MAX_TOOL_CALLS)
                .clamp(0, u32::MAX as i64) as u32,
            lang_support: cfg.get(KEY_CONFIG_SERVER_AGENT_TOOLS_FS_LANG_SUPPORT),
            audit_yourself: cfg.get(KEY_CONFIG_SERVER_AGENT_TOOLS_AUDIT_YOURSELF),
            auditor,
            export,
            global_agents: global_root.join("agents"),
            source: source.clone(),
            rules: cfg.web_rules(),
            #[cfg(feature = "browser")]
            browser: Arc::new(crate::browser::Setup {
                options: crate::browser::BrowserOptions {
                    bin: cfg
                        .get(KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_BIN)
                        .map(PathBuf::from),
                    profile_dir: cfg
                        .get(KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_PROFILE_DIR)
                        .map(PathBuf::from),
                    idle: count_secs(cfg.get(KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_IDLE_SECS)),
                    extra_args: cfg.get(KEY_CONFIG_SERVER_AGENT_TOOLS_BROWSER_EXTRA_ARGS),
                },
            }),
        };
        let inner = Arc::new(Inner {
            writer,
            reader: pool,
            settings,
            out,
            ask,
            batch: Arc::new(crate::server::agent::tools::engine::Engine),
            source,
            slots,
            defaults: Arc::new(defaults),
            visions,
            task_timeout: count_secs(cfg.get(KEY_CONFIG_SERVER_AGENT_SUBAGENT_TIMEOUT_SECS)),
        });
        inner.slots.attach(&inner);
        Ok(Self { inner })
    }

    // The list a session's `todo` calls add up to: the switch, then a replay. The api door hands this over as a front end's starting point.
    pub fn todo(
        &self,
        session: i64,
    ) -> Result<Vec<crate::server::agent::tools::memo::todo::state::TodoItem>> {
        crate::server::agent::tools::memo::todo::replay::current(
            self.inner.source.as_ref(),
            session,
        )
    }

    // Open a session. It stays lazy until the first message arrives.
    pub fn book(&self, birth: Birth) -> Result<i64> {
        let id = birth.session;
        bind(&self.inner, birth)?;
        Ok(id)
    }

    // Deliver one message: a turn opens now, or the call fails. Nothing is queued here.
    pub fn deliver(&self, session: i64, msg: Message) -> Result<i64> {
        if Source::child(self.inner.source.as_ref(), session).is_some() {
            bail!("session {session} is a sub-session; it takes no messages");
        }
        let handle = self.handle(session)?;
        start_turn(&self.inner, &handle, start_of(&handle, msg), false)
    }

    // The front end's slot: written whole, taken by the loop, cleared by the front end.
    pub fn write_mail(&self, session: i64, letter: Letter) -> Result<()> {
        let handle = self.handle(session)?;
        handle.mailbox.write(letter);
        kick(&self.inner, &handle);
        Ok(())
    }

    pub fn clear_mail(&self, session: i64) -> Result<()> {
        self.handle(session)?.mailbox.del();
        Ok(())
    }

    pub fn interrupt(&self, session: i64) {
        if let Ok(handle) = self.handle(session) {
            handle.interrupt();
        }
    }

    pub fn drop(&self, id: i64) {
        unbook(&self.inner, id);
    }

    // Stop every session and wait for its turn to end: the server closes its database only after this.
    pub fn halt(&self, wait: std::time::Duration) {
        let handles = self.inner.slots.sessions();
        for handle in &handles {
            unbook(&self.inner, handle.id);
        }
        let deadline = std::time::Instant::now() + wait;
        for handle in handles {
            while handle.busy.load(Ordering::Acquire) {
                let left = deadline.saturating_duration_since(std::time::Instant::now());
                if left.is_zero() {
                    break;
                }
                handle.wait_idle_for(left);
            }
        }
    }

    // A rewind rewrote this session's list: drop the cache and read it again.
    pub fn forget(&self, session: i64) {
        let Ok(handle) = self.handle(session) else {
            return;
        };
        if let Err(e) = handle.transcript().reload() {
            crate::platform::log::warn(
                "loop",
                format!("session {session}: history reload failed: {e:#}"),
            );
        }
        crate::platform::mem::reclaim();
        // A rewind cuts the rows behind aliases; the tool side holds a snapshot, so read it again.
        match self.inner.source.aliases(session) {
            Ok(aliases) => {
                handle.env().aliases = Aliases::new(self.inner.defaults.aliases.clone(), aliases);
            }
            Err(e) => crate::platform::log::warn(
                "loop",
                format!("session {session}: alias reload failed: {e:#}"),
            ),
        }
    }

    // Apply one change; a `Cwd` change answers the directory it landed on. An unbooked session is written straight from its rows, since nothing but a turn needs it awake.
    pub fn change(&self, session: i64, change: Change) -> Result<Option<std::path::PathBuf>> {
        change::apply(&self.inner, session, change)
    }

    // Set the rung an already-booked session runs with; a session not on the table has no memory to hold it.
    pub(crate) fn apply_effort(&self, session: i64, effort: crate::server::config::Effort) {
        if let Some(handle) = self.inner.slots.get(session) {
            handle.config_mut().effort = effort;
        }
    }

    // The rung a session runs with now; `auto` for one not on the table, whose rung has no memory to keep.
    pub(crate) fn effort_value(&self, session: i64) -> &'static str {
        self.inner
            .slots
            .get(session)
            .map(|handle| handle.config().effort.as_str())
            .unwrap_or("auto")
    }

    // Is this session on the table?
    pub fn booked(&self, session: i64) -> bool {
        self.inner.slots.get(session).is_some()
    }

    // The directory a booked session stands in.
    pub fn cwd(&self, session: i64) -> Option<std::path::PathBuf> {
        self.inner.slots.get(session).map(|handle| handle.cwd())
    }

    fn handle(&self, session: i64) -> Result<Arc<Handle>> {
        self.inner
            .slots
            .get(session)
            .with_context(|| format!("session {session} is not booked"))
    }
}

// One session on the table: its two sides built from the birth.
pub(crate) fn bind(inner: &Arc<Inner>, birth: Birth) -> Result<Arc<Handle>> {
    let transcript = Arc::new(super::history::Transcript::open(
        inner.reader.clone(),
        birth.session,
    )?);
    // The handle's directory is one every tool can enter: a row whose directory has since gone lands in the temp dir instead of failing every `shell` call.
    let cwd: Cwd = Arc::new(std::sync::RwLock::new(
        crate::server::agent::tools::workspace::standing_dir(&birth.cwd),
    ));
    let stop = crate::platform::stop::Stop::new();
    let own = format!("{}:{}", birth.provider, birth.model);
    let env = inner.defaults.session(
        birth.session,
        cwd.clone(),
        birth.tools.clone(),
        stop,
        birth.vision,
        &own,
    )?;
    let handle = Arc::new(Handle::new(birth, env, cwd, transcript));
    crate::platform::mem::reclaim();
    if !inner.slots.insert(handle.id, handle.clone()) {
        bail!("session {} is already booked", handle.id);
    }
    Ok(handle)
}
pub(crate) fn book_child(inner: &Arc<Inner>, birth: Birth, start: String) -> Result<Arc<Handle>> {
    let handle = bind(inner, birth)?;
    start_turn(
        inner,
        &handle,
        pen::turn::Start::User {
            prefix: None,
            text: start,
            suffix: None,
        },
        false,
    )?;
    Ok(handle)
}

// Take a session off the table: its job service, its child state, its handle.
pub(crate) fn unbook(inner: &Arc<Inner>, id: i64) {
    inner.source.detach(id);
    if let Some(handle) = inner.slots.remove(id) {
        handle.gone.store(true, Ordering::Release);
        handle.interrupt();
    }
    // A finished session keeps no browser tabs: the work and search tabs belong to the session's life, not to the browser's.
    #[cfg(feature = "browser")]
    crate::browser::close_session(id);
    crate::platform::mem::reclaim();
}

// Start a turn if the session is idle and mail or a wake is waiting.
pub(crate) fn kick(inner: &Arc<Inner>, handle: &Arc<Handle>) {
    if handle.gone.load(Ordering::Acquire) || handle.busy.load(Ordering::Acquire) {
        return;
    }
    let Some(next) = next_start(handle) else {
        return;
    };
    let queued = next.queued();
    let start = next.start();
    if let Err(e) = start_turn(inner, handle, start, queued) {
        crate::platform::log::error(
            "loop",
            format!("session {}: queued mail did not start: {e:#}", handle.id),
        );
        next.requeue(handle);
    }
}

fn open_turn(
    inner: &Inner,
    handle: &Handle,
    start: pen::turn::Start,
    queued: bool,
) -> Result<(i64, Mode)> {
    let wake = match &start {
        pen::turn::Start::Wake { text } => Some(text.clone()),
        _ => None,
    };
    let (user, prefix, suffix) = match &start {
        pen::turn::Start::User {
            text,
            prefix,
            suffix,
        } => (Some(text.clone()), prefix.clone(), suffix.clone()),
        _ => (None, None, None),
    };
    handle.stop.reset();
    let mode = mode_of(&start);
    let cwd = handle.cwd();
    let model = Some(handle.model());
    let (turn, opening) = pen::turn::open(&inner.writer, handle.id, start, &cwd, model)?;
    if let Some((block_id, opening)) = opening {
        handle.transcript().append_user(turn, block_id, opening);
    }
    handle.transcript().started();
    if queued {
        inner.emit(
            handle.id,
            Element::Mailbox {
                turn,
                text: user,
                prefix,
                suffix,
            },
        );
    }
    if let Some(text) = wake {
        inner.emit(handle.id, Element::Stream(Stream::Wake(text)));
    }
    Ok((turn, mode))
}

fn start_turn(
    inner: &Arc<Inner>,
    handle: &Arc<Handle>,
    start: pen::turn::Start,
    queued: bool,
) -> Result<i64> {
    if handle
        .busy
        .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
        .is_err()
    {
        bail!("session {} is already in a turn", handle.id);
    }
    if handle.gone.load(Ordering::Acquire) {
        handle.mark_idle();
        bail!("session {} is gone", handle.id);
    }
    let first = handle.transcript().blank();
    let (turn, mode) = match open_turn(inner, handle, start, queued) {
        Ok(pair) => pair,
        Err(e) => {
            handle.mark_idle();
            return Err(e);
        }
    };
    let inner = inner.clone();
    let thread_handle = handle.clone();
    let spawned = std::thread::Builder::new()
        .name(format!("turn-{}", thread_handle.id))
        .spawn(move || {
            // The handle goes back to idle however this thread ends, a panic included.
            let mut guard = TurnGuard {
                inner: inner.clone(),
                handle: thread_handle.clone(),
                pending_close: None,
            };
            let mut current = turn;
            let mut mode = mode;
            let mut first_turn = first;
            loop {
                let mut last_prompt = None;
                let outcome = turn::cycle::run(
                    &inner,
                    &thread_handle,
                    current,
                    mode.clone(),
                    first_turn,
                    &mut guard.pending_close,
                    &mut last_prompt,
                );
                first_turn = false;
                let next = match outcome {
                    Ok(turn::Stop::User) => next_start(&thread_handle)
                        .filter(|_| !thread_handle.gone.load(Ordering::Acquire))
                        .map(|n| (n.start(), n.queued())),
                    Ok(_) if should_auto_compact(&inner, &thread_handle, last_prompt) => {
                        let compact = Message::Compact {
                            retention: None,
                            focus: None,
                        };
                        Some((start_of(&thread_handle, compact), false))
                    }
                    Ok(_) => None,
                    Err(e) => {
                        crate::platform::log::error(
                            "loop",
                            format!("session {}: turn {current} died: {e:#}", thread_handle.id),
                        );
                        None
                    }
                };
                let Some((start, queued)) = next else {
                    break;
                };
                if let Some(el) = guard.pending_close.take() {
                    inner.emit(thread_handle.id, el);
                }
                match open_turn(&inner, &thread_handle, start, queued) {
                    Ok((next_turn, next_mode)) => {
                        current = next_turn;
                        mode = next_mode;
                    }
                    Err(e) => {
                        crate::platform::log::error(
                            "loop",
                            format!(
                                "session {}: next turn did not open: {e:#}",
                                thread_handle.id
                            ),
                        );
                        break;
                    }
                }
            }
        });
    if let Err(e) = spawned {
        handle.mark_idle();
        return Err(e.into());
    }
    Ok(turn)
}

fn should_auto_compact(inner: &Inner, handle: &Handle, last_prompt: Option<u64>) -> bool {
    !handle.gone.load(Ordering::Acquire)
        && inner.source.child(handle.id).is_none()
        && handle
            .config()
            .auto_compact
            .zip(last_prompt)
            .is_some_and(|(limit, used)| used > limit)
}

// A turn thread's share of the handle: the one exit that turns it back to idle, emits its closing receipt, and starts any waiting mail.
struct TurnGuard {
    inner: Arc<Inner>,
    handle: Arc<Handle>,
    pending_close: Option<Element>,
}

impl Drop for TurnGuard {
    fn drop(&mut self) {
        self.handle.stop.reset();
        self.handle.mark_idle();
        if let Some(el) = self.pending_close.take() {
            self.inner.emit(self.handle.id, el);
        }
        kick(&self.inner, &self.handle);
    }
}

fn mode_of(start: &pen::turn::Start) -> Mode {
    match start {
        pen::turn::Start::Compact {
            retention,
            instruction,
            ..
        } => Mode::Compact {
            retention: *retention,
            instruction: instruction.clone(),
        },
        _ => Mode::Normal,
    }
}

// One message as the turn it opens. A compaction's opening block is the instruction itself: one rendering, stored as the record and sent as the request's last message.
fn start_of(handle: &Handle, msg: Message) -> pen::turn::Start {
    match msg {
        Message::Submit {
            prefix,
            text,
            suffix,
        } => pen::turn::Start::User {
            prefix,
            text,
            suffix,
        },
        Message::Compact { retention, focus } => {
            let template = handle.config().compact;
            let instruction = crate::server::agent::request::compact::render_instruction(
                &template,
                focus.as_deref().unwrap_or(""),
            );
            pen::turn::Start::Compact {
                retention,
                instruction,
            }
        }
    }
}

// What the scheduler takes next: a wake text, or the front end's one letter.
enum Next {
    Wake(String),
    Send(Letter),
}

impl Next {
    // `true` = this came from the front end's slot.
    fn queued(&self) -> bool {
        matches!(self, Next::Send(_))
    }

    fn start(&self) -> pen::turn::Start {
        match self {
            Next::Wake(text) => pen::turn::Start::Wake { text: text.clone() },
            Next::Send(letter) => pen::turn::Start::User {
                prefix: letter.prefix.clone(),
                text: letter.text.clone(),
                suffix: letter.suffix.clone(),
            },
        }
    }

    fn requeue(&self, handle: &Handle) {
        match self {
            Next::Wake(text) => handle.mailbox.push_wake(text.clone()),
            Next::Send(letter) => handle.mailbox.write(letter.clone()),
        }
    }
}

fn next_start(handle: &Handle) -> Option<Next> {
    if let Some(text) = handle.mailbox.take_wake() {
        return Some(Next::Wake(text));
    }
    handle.mailbox.take().map(Next::Send)
}

// A count a config value holds: never negative.
fn count(value: i64) -> usize {
    value.max(0) as usize
}

// A number of seconds a config value holds: at least one.
fn count_secs(value: i64) -> std::time::Duration {
    std::time::Duration::from_secs(value.max(1) as u64)
}
