// Tool approval contract: user decisions, layered `audit.json` rules, and the host-side `Auditor` port.

use std::path::Path;
use std::sync::Arc;

// One user approval decision for a warn-tier tool action.
#[derive(Debug, Clone)]
pub enum AuditDecision {
    Allow,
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
