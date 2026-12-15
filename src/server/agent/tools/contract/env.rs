// One session's conditions for its whole life: budgets, shell, folders, and the reads it holds.

use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use super::view::{Export, Source};
use crate::server::agent::tools::workspace::Workspace;
#[cfg(feature = "browser")]
use crate::server::config::rules::Rules;

// What a tool reads: one session's conditions, built when it was booked.
pub struct Env {
    // The working directory handle every call reads.
    pub workspace: Workspace,
    pub limits: Limits,
    // What `grep` expands and what it folds.
    pub grep: GrepLimits,
    pub shell: ShellEnv,
    // The session's stop signal; a tool that blocks registers what stopping it means.
    pub stop: Arc<crate::platform::stop::Stop>,
    pub session: i64,
    pub batch_len: usize,
    pub tools: BTreeSet<String>,
    // The roster a child may be named: the models flagged for children, plus the session's own.
    pub models: ModelNames,
    pub aliases: Aliases,
    // The budget a spawned sub-session gets when the call names none.
    pub default_budget: u32,
    // Documents the user keeps current: `.md` stems, upper-cased; a listing never dates them.
    pub persistent_docs: Arc<[String]>,
    // Whether FS writes run external language tools (parse gates, static checks, targeted tests, commit-time formatting).
    pub lang_support: bool,
    // Whether warn-tier tool actions require single-shot user approval instead of running with a warning.
    pub audit_yourself: bool,
    // Single-shot user approval hook used when `audit_yourself` is enabled.
    pub auditor: Option<Arc<dyn Auditor>>,
    // Whether the session's model takes image parts on the wire.
    pub vision: bool,
    pub export: Arc<dyn Export>,
    pub paths: Paths,
    pub source: Arc<dyn Source>,
    // The site rules `browser` narrows a page with, and how its browser is launched: both read once, when the config was loaded.
    #[cfg(feature = "browser")]
    pub rules: Arc<Rules>,
    #[cfg(feature = "browser")]
    pub browser: Arc<crate::browser::Setup>,
    // What this conversation's reads have already shown the model.
    pub seen: Seen,
    // The batch now running, so a tool can merge the siblings that touch its own file.
    pub batch: Vec<crate::server::agent::request::contract::ToolCall>,
    // The call now running; empty outside a run.
    pub current: String,
    // What a merged run has already produced for the siblings after it, by call id.
    pub handed: BTreeMap<String, Answer>,
    // One written call per shell: the audit hangs the batch's check lines there.
    pub shells: Vec<Shell>,

    // What this session has written, committed, or deleted: the files a commit may name.
    pub ledger: Ledger,

    // The commit message a batch asked for; the audit commits once its check has passed.
    pub pending: Option<String>,

    // Everything this batch has read of the tree, shared by `read` and `grep`: let go when the batch ends, and at once when a shell runs or a directory moves.
    pub(crate) lang: crate::server::agent::tools::fs::lang::graph::Loader,

    // This batch's file transaction: every write and splice gathered per file, its snapshots taken before anything lands.
    pub(crate) plan: crate::server::agent::tools::fs::transaction::Plan,
}

// Where the batch's audit hangs one written call's check lines.
#[derive(Clone)]
pub struct Slot {
    // The lines the edit now occupies in the written file.
    pub landing: Option<(usize, usize)>,
    // The line of the answer's text the audit's lines hang after.
    pub insert_at: usize,
}

// One written call, as the batch's audit sees it.
#[derive(Clone)]
pub struct Shell {
    // The call whose answer the audit finishes.
    pub call_id: String,
    // The written file, as the compiler names it against its crate root.
    pub mine: String,
    // The crate the written file belongs to.
    pub root: PathBuf,
    // The written file itself.
    pub file: PathBuf,
    pub unfold: bool,
    // The whole file was written: the fault's own seam stands under the answer.
    pub seam: bool,
    // Where the audit's lines hang.
    pub slots: Vec<Slot>,
}

// One finished call's answer, kept for its own turn in the batch.
#[derive(Debug, Clone)]
pub struct Answer {
    pub text: String,
    pub memo: Option<serde_json::Value>,
    // One outcome for the whole file: a single failed range makes it failed.
    pub items: Vec<crate::server::agent::request::contract::ItemOk>,
    // Why the call was refused before any of its ranges could be read.
    pub refusal: Option<String>,
}

// The session's reading memory: one module card per directory, and the stamp of every file it has read. A compaction clears it, because the conversation no longer holds what was shown.
#[derive(Debug, Default)]
pub struct Seen {
    // Module directories whose context card has been shown.
    pub dirs: std::collections::HashSet<PathBuf>,
    // Every file the model has read in this conversation: its license to write it.
    pub files: BTreeMap<PathBuf, License>,
}

// Every file this session touched, and what git knew of it before the model did: the record a commit reads to name its paths and to keep the user's own work out of them.
#[derive(Debug, Default)]
pub struct Ledger {
    // One row per file the session wrote, created or deleted, in the order it first touched them.
    pub files: Vec<Written>,
}

// One file's turn in the session: what it was before the model reached it, and whether it has changed since.
#[derive(Debug, Clone)]
pub struct Written {
    // The file's real path.
    // The file's real path.
    pub path: PathBuf,

    // Whether git tracked it when the session first touched it.
    pub tracked: bool,

    // Whether git already held an uncommitted change of the user's when the session first touched it: a commit then must not name the file, or their work rides under the model's message.
    pub dirty: bool,

    // Whether the model deleted it.
    pub deleted: bool,
}

impl Ledger {
    // The row for one file, made on first sight with whether git tracked it and whether it already carried the user's own change.
    pub fn open(&mut self, path: PathBuf, git: (bool, bool)) -> &mut Written {
        let at = match self.files.iter().position(|held| held.path == path) {
            Some(at) => at,
            None => {
                let (tracked, dirty) = git;
                self.files.push(Written {
                    path,
                    tracked,
                    dirty,
                    deleted: false,
                });
                self.files.len() - 1
            }
        };
        &mut self.files[at]
    }

    // Record one file one tool just wrote.
    pub fn note(&mut self, path: PathBuf, git: (bool, bool)) {
        let row = self.open(path, git);
        row.deleted = false;
    }

    pub fn gone(&mut self, path: PathBuf, tracked: bool) {
        let row = self.open(path, (tracked, false));
        row.deleted = true;
    }
}

impl Seen {
    // Record one file's text as the version this conversation has seen.
    pub(crate) fn stamp(&mut self, path: PathBuf, text: &str) {
        self.files.insert(path, License::of(text));
    }

    // Record a pre-hashed licence (e.g. from streaming a plain-text file).
    pub(crate) fn stamp_license(&mut self, path: PathBuf, license: License) {
        self.files.insert(path, license);
    }

    // Take away one file's licence to be written until it is read again.
    pub(crate) fn revoke(&mut self, path: &Path) {
        if let Some(license) = self.files.get_mut(path) {
            license.approval = false;
        }
    }
}

// One file's licence to be written by `splice`: a read granted it, a batch that is not whole or a drift on disk can revoke it.
#[derive(Debug, Clone)]
pub struct License {
    // A read or a clean write granted it; a batch that is not whole revokes it.
    pub approval: bool,
    // The content hash at the granting moment; a write is refused if the file no longer matches.
    pub hash: String,
}

impl License {
    // A licence over one text's UTF-8 bytes, granted now.
    pub fn of(text: &str) -> Self {
        let mut hasher = DefaultHasher::new();
        hasher.write(text.as_bytes());
        Self::from_hash(hasher.finish())
    }

    // A licence from a streaming byte hash over the full file.
    pub fn from_hash(hash: u64) -> Self {
        Self {
            approval: true,
            hash: format!("{hash:016x}"),
        }
    }

    // The text's own fingerprint, as one hex word: what a commit and a deletion both compare against.
    pub fn hash_of(&self) -> &str {
        &self.hash
    }

    // Does this text still stand where the licence was granted?
    pub fn matches(&self, text: &str) -> bool {
        self.hash == License::of(text).hash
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

// The model roster a session offers its children: address → display name.
pub type ModelNames = std::collections::BTreeMap<String, String>;

// One model as the table holds it: its display name and whether `task` may offer it.
#[derive(Debug, Clone)]
pub struct ModelFacts {
    pub name: String,
    pub subagent: bool,
}

// The whole model table: address → facts, as the config knew it when the loop was built.
pub type Models = std::collections::BTreeMap<String, ModelFacts>;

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

// What every session's [`Env`] starts from: the process-level facts, read once.
#[derive(Clone)]
pub struct Defaults {
    pub limits: Limits,
    pub grep: GrepLimits,
    pub shell: ShellEnv,
    pub aliases: BTreeMap<String, String>,
    pub models: Models,
    pub default_budget: u32,
    pub persistent_docs: Arc<[String]>,
    pub lang_support: bool,
    pub audit_yourself: bool,
    pub auditor: Option<Arc<dyn Auditor>>,
    pub export: Arc<dyn Export>,
    pub paths: Paths,
    pub source: Arc<dyn Source>,
    #[cfg(feature = "browser")]
    pub rules: Arc<Rules>,
    #[cfg(feature = "browser")]
    pub browser: Arc<crate::browser::Setup>,
}

impl Defaults {
    // One session's conditions: its own directory, tools, roster, aliases and stop flag.
    pub fn session(
        &self,
        session: i64,
        cwd: super::call::Cwd,
        tools: Vec<String>,
        stop: Arc<crate::platform::stop::Stop>,
        vision: bool,
        own: &str,
    ) -> anyhow::Result<Env> {
        Ok(Env {
            workspace: Workspace::new(cwd),
            limits: self.limits,
            grep: self.grep,
            shell: self.shell.clone(),
            stop: stop.clone(),
            session,
            batch_len: 0,
            tools: tools.into_iter().collect(),
            models: roster(&self.models, own),
            aliases: Aliases::new(self.aliases.clone(), self.source.aliases(session)?),
            default_budget: self.default_budget,
            persistent_docs: Arc::clone(&self.persistent_docs),
            lang_support: self.lang_support,
            audit_yourself: self.audit_yourself,
            auditor: self.auditor.clone(),
            vision,
            export: self.export.clone(),
            paths: self.paths.clone(),
            source: self.source.clone(),
            #[cfg(feature = "browser")]
            rules: Arc::clone(&self.rules),
            #[cfg(feature = "browser")]
            browser: Arc::clone(&self.browser),
            seen: Seen::default(),
            batch: Vec::new(),
            current: String::new(),
            handed: BTreeMap::new(),
            shells: Vec::new(),
            ledger: Ledger::default(),
            pending: None,
            lang: crate::server::agent::tools::fs::lang::graph::Loader::with_stop(stop),
            plan: crate::server::agent::tools::fs::transaction::Plan::default(),
        })
    }
}

// What `shell` runs with.
#[derive(Clone)]
pub struct ShellEnv {
    pub timeout: Duration,
    pub backend: crate::platform::shell::Shell,
}

// One user approval decision for a warn-tier tool action.
#[derive(Debug, Clone)]
pub enum AuditDecision {
    Allow,
    AllowPattern(Vec<String>),
    Deny(Option<String>),
}

// Details of one warn-tier action waiting for user approval.
pub struct AuditRequest<'a> {
    pub session: i64,
    pub tool: &'a str,
    pub cwd: &'a Path,
    pub reasons: &'a str,
    pub detail: &'a str,
    pub patterns: &'a [String],
    // Optional syntax-highlight JSON produced by `fs::lang::code_memo`.
    pub spans: Option<&'a str>,
    pub stop: &'a Arc<crate::platform::stop::Stop>,
}

// One layer of tool audit rules loaded from `audit.json`: allowlist, warn/ask list, and blocklist.
#[derive(Debug, Clone, Default)]
pub struct AuditRules {
    pub allow: Vec<String>,
    pub warn: Vec<String>,
    pub block: Vec<String>,
}

// Effective audit policy for one tool: project rules override global rules, plus session allow/block lists.
#[derive(Debug, Clone, Default)]
pub struct AuditPolicy {
    pub session_allow: Vec<String>,
    pub session_block: Vec<String>,
    pub project: AuditRules,
    pub global: AuditRules,
}

// Approval hook for warn-tier actions when `auditYourself` is enabled, plus layered `audit.json` policy lookup.
pub trait Auditor: Send + Sync {
    // Load the active session, project, and global policy for `tool`.
    fn policy(&self, session: i64, tool: &str, cwd: &Path) -> AuditPolicy;

    // Ask the user to approve one action; blocks until answered, interrupted, or disconnected.
    fn audit(&self, req: AuditRequest<'_>) -> anyhow::Result<AuditDecision>;
}

// Glob matcher supporting `*` (any sequence) and `?` (single char) for session-scoped approvals.
pub fn glob_matches(pattern: &str, candidate: &str, case_insensitive: bool) -> bool {
    let pat: Vec<char> = if case_insensitive {
        pattern.to_ascii_lowercase().chars().collect()
    } else {
        pattern.chars().collect()
    };
    let text: Vec<char> = if case_insensitive {
        candidate.to_ascii_lowercase().chars().collect()
    } else {
        candidate.chars().collect()
    };
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_p: Option<usize> = None;
    let mut star_t = 0usize;

    while ti < text.len() {
        if pi < pat.len() && (pat[pi] == '?' || pat[pi] == text[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pat.len() && pat[pi] == '*' {
            star_p = Some(pi);
            pi += 1;
            star_t = ti;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < pat.len() && pat[pi] == '*' {
        pi += 1;
    }
    pi == pat.len()
}

// The one folder a sub-session reads from that is not the project's own: the user's templates. The project's `.mypi` is taken from the live working directory at call time.
#[derive(Debug, Clone)]
pub struct Paths {
    // The templates that belong to the user, not to this project.
    pub global_agents: PathBuf,
}
