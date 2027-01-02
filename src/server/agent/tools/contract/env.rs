// One session's conditions for its whole life: process-level defaults, session state, and the active batch's transient run state.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::audit::Auditor;
use super::view::{Export, Source};
use crate::server::agent::tools::fs::license::{Ledger, Seen};
use crate::server::agent::tools::workspace::Workspace;
use crate::server::config::rules::Rules;

// What a tool reads: process-level defaults, one session's own state, and the active batch's transient run state.
pub struct Env {
    // Process-level read-only configuration and shared services, built once when the loop starts.
    pub defaults: Arc<Defaults>,

    // The working directory handle every call reads.
    pub workspace: Workspace,
    // The session's stop signal; a tool that blocks registers what stopping it means.
    pub stop: Arc<crate::platform::stop::Stop>,
    pub session: i64,
    pub tools: BTreeSet<String>,
    // The roster a child may be named: the models flagged for children, plus the session's own.
    pub models: ModelNames,
    pub aliases: Aliases,
    // Whether the session's model takes image parts on the wire.
    pub vision: bool,
    // What this conversation's reads have already shown the model.
    pub(crate) seen: Seen,
    // What this session has written, committed, or deleted: the files a commit may name.
    pub(crate) ledger: Ledger,

    // Transient state that lives only for one `Engine::run` batch and is reset at every batch boundary.
    pub run: BatchRun,
}

// Per-batch transient state owned by `Engine::run` and cleared when the batch ends.
pub struct BatchRun {
    // The batch now running, so a tool can merge the siblings that touch its own file.
    pub batch: Vec<crate::server::agent::contract::types::ToolCall>,
    // The call now running; empty outside a run.
    pub current: String,
    // Everything this batch has read of the tree, shared by `read` and `grep`: let go when the batch ends, and at once when a shell runs or a directory moves.
    pub(crate) lang: crate::server::agent::tools::fs::lang::graph::Loader,
    // This batch's file transaction: snapshots, changes, and merged answers.
    pub(crate) plan: crate::server::agent::tools::fs::transaction::Plan,
    // This batch's post-batch audit shells and queued commit message.
    pub(crate) audit: crate::server::agent::tools::fs::audit::Audit,
}

impl BatchRun {
    pub(crate) fn new(stop: Arc<crate::platform::stop::Stop>) -> Self {
        Self {
            batch: Vec::new(),
            current: String::new(),
            lang: crate::server::agent::tools::fs::lang::graph::Loader::with_stop(stop),
            plan: crate::server::agent::tools::fs::transaction::Plan::default(),
            audit: crate::server::agent::tools::fs::audit::Audit::default(),
        }
    }

    // Drop every per-batch artifact and hand loader pages back when a batch finishes.
    pub(crate) fn clear(&mut self) {
        self.batch.clear();
        self.current.clear();
        self.lang.clear();
        self.plan = crate::server::agent::tools::fs::transaction::Plan::default();
        self.audit = crate::server::agent::tools::fs::audit::Audit::default();
    }
}

impl Env {
    // Is this tool in the session's list? The profile gate reads the same list.
    pub fn allows(&self, name: &str) -> bool {
        self.tools.contains(name)
    }

    // Does this session hold only the file tools plus a subagent's own `final`, and nothing that could run a command? Only then may `write` commit, delete, and read `.commitmessage` as a trigger: with no shell those are the only hands it has.
    pub fn bare_hands(&self) -> bool {
        const WANTED: [&str; 5] = ["read", "grep", "edit", "splice", "write"];
        // A subagent always carries `final` on top of its template's tools; it runs no command, so it is no extra hand.
        const FINAL: &str = "final";
        self.tools.len() <= WANTED.len() + 1
            && self
                .tools
                .iter()
                .all(|name| name.as_str() == FINAL || WANTED.contains(&name.as_str()))
    }
}

// Aliases in two layers: the user's, from config, above the session's, from the database.
pub struct Aliases {
    user: BTreeMap<String, String>,
    session: BTreeMap<String, String>,
}

// Which layer an alias came from.
#[derive(Clone, Copy)]
pub enum AliasSource {
    Config,
    Session,
}

impl AliasSource {
    pub fn tag(self) -> &'static str {
        match self {
            AliasSource::Config => "config",
            AliasSource::Session => "session",
        }
    }
}

impl Aliases {
    pub fn new(user: BTreeMap<String, String>, session: BTreeMap<String, String>) -> Self {
        Self { user, session }
    }

    // The config layer wins: a session row under a config name is never read.
    pub fn get(&self, name: &str) -> Option<&str> {
        self.user
            .get(name)
            .or_else(|| self.session.get(name))
            .map(String::as_str)
    }

    // Every alias, config layer first; session rows under a config name are dropped.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str, AliasSource)> {
        let user = self
            .user
            .iter()
            .map(|(name, command)| (name.as_str(), command.as_str(), AliasSource::Config));
        let session = self
            .session
            .iter()
            .filter(|(name, _)| !self.user.contains_key(name.as_str()))
            .map(|(name, command)| (name.as_str(), command.as_str(), AliasSource::Session));
        user.chain(session)
    }

    // Is this name fixed by the config? A session write cannot take it.
    pub fn fixed(&self, name: &str) -> bool {
        self.user.contains_key(name)
    }

    // A write lands in the session layer only.
    pub fn set(&mut self, name: String, command: String) {
        self.session.insert(name, command);
    }

    // Removing only reaches the session layer; a config name stays.
    pub fn unset(&mut self, name: &str) -> Option<String> {
        self.session.remove(name)
    }
}

// Inline budget for one tool result.
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub lines: usize,
    pub bytes: usize,
}

// What `grep` folds by: two counts, one for the items and one for the fold.
#[derive(Debug, Clone, Copy)]
pub struct GrepLimits {
    // Items an answer expands whole, every line of them.
    pub deep: usize,
    // Items it sketches; more than this folds to per-file counts.
    pub fold: usize,
}

// The model roster a session offers its children: address -> display name.
pub type ModelNames = BTreeMap<String, String>;

// One model as the table holds it: its display name and whether `task` may offer it.
#[derive(Debug, Clone)]
pub struct ModelFacts {
    pub name: String,
    pub subagent: bool,
}

// The whole model table: address -> facts, as the config knew it when the loop was built.
pub type Models = BTreeMap<String, ModelFacts>;

// The roster one session sees: every model flagged for children, plus its own.
pub fn roster(models: &Models, own: &str) -> ModelNames {
    let mut out: ModelNames = models
        .iter()
        .filter(|(_, facts)| facts.subagent)
        .map(|(address, facts)| (address.clone(), facts.name.clone()))
        .collect();
    let name = models
        .get(own)
        .map(|facts| facts.name.clone())
        .unwrap_or_else(|| own.to_string());
    out.insert(own.to_string(), name);
    out
}

// What `shell` runs with.
#[derive(Clone)]
pub struct ShellEnv {
    pub timeout: Duration,
    pub backend: crate::platform::shell::Shell,
    // API key env var names referenced in `models.yml`, removed from tool subprocesses.
    pub hidden_env: Arc<[String]>,
}

// What every session's `Env` starts from: the process-level facts, read once.
#[derive(Clone)]
pub struct Defaults {
    pub limits: Limits,
    pub grep: GrepLimits,
    pub shell: ShellEnv,
    pub aliases: BTreeMap<String, String>,
    pub models: Models,
    pub default_budget: u32,
    pub lang_support: bool,
    pub audit_yourself: bool,
    pub auditor: Option<Arc<dyn Auditor>>,
    pub export: Arc<dyn Export>,
    // User-level subagent templates folder (project `.mypi/agents` is read from live cwd).
    pub global_agents: PathBuf,
    pub source: Arc<dyn Source>,
    pub rules: Arc<Rules>,
    #[cfg(feature = "browser")]
    pub browser: Arc<crate::browser::Setup>,
}

impl Defaults {
    // One session's conditions: its own directory, tools, roster, aliases and stop flag.
    pub fn session(
        self: &Arc<Self>,
        session: i64,
        cwd: super::call::Cwd,
        tools: Vec<String>,
        stop: Arc<crate::platform::stop::Stop>,
        vision: bool,
        own: &str,
    ) -> anyhow::Result<Env> {
        Ok(Env {
            defaults: Arc::clone(self),
            workspace: Workspace::new(cwd),
            stop: stop.clone(),
            session,
            tools: tools.into_iter().collect(),
            models: roster(&self.models, own),
            aliases: Aliases::new(self.aliases.clone(), self.source.aliases(session)?),
            vision,
            seen: Seen::default(),
            ledger: Ledger::default(),
            run: BatchRun::new(stop),
        })
    }
}
