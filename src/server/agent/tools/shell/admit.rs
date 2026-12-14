// The one way raw command text becomes a spawnable line: aliases, stored texts, then the guard.

use std::path::Path;

use anyhow::{Result, bail};

use super::atoms::Dialect;
use super::{guard, segment};
use crate::platform::log;
use crate::platform::shell::Shell;
use crate::server::agent::tools::contract::env::{Aliases, AuditDecision, AuditRequest, Env};
use crate::server::agent::tools::contract::view::Export;
use crate::server::agent::tools::fs::lang::code_memo;
use crate::server::agent::tools::workspace::unverbatim;

// A command that passed the gate, plus the rule ids the guard warned about.
pub(crate) struct Admitted {
    pub cmd: String,
    pub warn: Option<String>,
}

// Alias expansion, `#<ref>` rewriting, then the guard on the final text.
pub(crate) fn admit(env: &Env, source: &str, raw: &str) -> Result<Admitted> {
    let shell = &env.shell.backend;
    let cmd = expand_alias(raw, &env.aliases);
    let cmd = rewrite_refs(&cmd, env.export.as_ref(), shell)?;
    if !shell.guarded() {
        return Ok(Admitted { cmd, warn: None });
    }
    let cwd = env.workspace.cwd();
    let zone = cwd
        .canonicalize()
        .map(unverbatim)
        .unwrap_or_else(|_| cwd.clone());
    let dialect = Dialect::of(shell);
    match guard::classify(&cmd, &zone, dialect) {
        guard::Verdict::Block(hits) => {
            let ids = dedup_ids(&hits);
            bail!("denied: {ids}")
        }
        guard::Verdict::Warn(hits) => {
            if !env.audit_yourself {
                return Ok(Admitted {
                    cmd,
                    warn: Some(dedup_ids(&hits)),
                });
            }
            let Some(auditor) = env.auditor.as_ref() else {
                let ids = dedup_ids(&hits);
                bail!("audit required ({ids}), but no approval handler is attached");
            };
            let ci = dialect.case_insensitive();
            // Filter out hits whose atomic command already matches a session, project, or global pattern approval.
            let pending: Vec<&guard::RuleHit> = hits
                .iter()
                .filter(|h| !auditor.permitted(env.session, "shell", &cwd, &h.atom_text, ci))
                .collect();
            if pending.is_empty() {
                return Ok(Admitted { cmd, warn: None });
            }
            let ids = dedup_hit_refs(&pending);
            let mut patterns: Vec<String> = Vec::new();
            for h in &pending {
                if let Some(p) = &h.pattern
                    && !patterns.contains(p)
                {
                    patterns.push(p.clone());
                }
            }
            let pseudo = match dialect {
                Dialect::Pwsh => Path::new("command.ps1"),
                Dialect::Posix => Path::new("command.sh"),
            };
            let spans = code_memo(pseudo, &cmd);
            let req = AuditRequest {
                session: env.session,
                tool: source,
                cwd: &cwd,
                reasons: &ids,
                detail: &cmd,
                patterns: &patterns,
                spans: spans.as_deref(),
                stop: &env.stop,
            };
            match auditor.audit(req)? {
                AuditDecision::Allow | AuditDecision::AllowPattern(_) => {
                    Ok(Admitted { cmd, warn: None })
                }
                AuditDecision::Deny(Some(reason)) if !reason.trim().is_empty() => {
                    bail!("denied by user ({ids}): {}", reason.trim())
                }
                AuditDecision::Deny(_) => bail!("denied by user ({ids})"),
            }
        }
        guard::Verdict::Allow => Ok(Admitted { cmd, warn: None }),
    }
}

fn dedup_ids(hits: &[guard::RuleHit]) -> String {
    let mut out: Vec<&str> = Vec::new();
    for h in hits {
        if !out.contains(&h.rule_id) {
            out.push(h.rule_id);
        }
    }
    out.join("+")
}

fn dedup_hit_refs(hits: &[&guard::RuleHit]) -> String {
    let mut out: Vec<&str> = Vec::new();
    for h in hits {
        if !out.contains(&h.rule_id) {
            out.push(h.rule_id);
        }
    }
    out.join("+")
}

// Replace the head word of every command segment; one layer, quoted words kept.
fn expand_alias(cmd: &str, aliases: &Aliases) -> String {
    let mut out = String::with_capacity(cmd.len());
    let mut copied = 0;
    for (start, end) in segment::heads(cmd) {
        let Some(expansion) = aliases.get(&cmd[start..end]) else {
            continue;
        };
        out.push_str(&cmd[copied..start]);
        out.push_str(expansion);
        copied = end;
    }
    out.push_str(&cmd[copied..]);
    out
}

// Turn every standalone `#<ref>` token in `cmd` into the quoted path of that stored text.
fn rewrite_refs(cmd: &str, export: &dyn Export, shell: &Shell) -> Result<String> {
    if !cmd.contains('#') {
        return Ok(cmd.to_string());
    }
    let mut rewritten = String::with_capacity(cmd.len());
    let mut resolved: Vec<(String, String)> = Vec::new();
    let bytes: Vec<char> = cmd.chars().collect();
    let is_boundary = |c: char| {
        c.is_whitespace() || matches!(c, '|' | ';' | '&' | '<' | '>' | '"' | '\'' | '(' | ')')
    };
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == '#' && (i == 0 || is_boundary(bytes[i - 1])) {
            let mut j = i + 1;
            while j < bytes.len() && bytes[j].is_ascii_alphanumeric() {
                j += 1;
            }
            let standalone = j == bytes.len() || is_boundary(bytes[j]);
            if j > i + 1 && standalone {
                let word: String = bytes[i + 1..j]
                    .iter()
                    .collect::<String>()
                    .to_ascii_lowercase();
                let cached = resolved
                    .iter()
                    .find(|(w, _)| *w == word)
                    .map(|(_, token)| token.clone());
                let token = match cached {
                    Some(token) => Some(token),
                    None => resolve(&word, export).map(|path| {
                        let token = shell.path_token(&path);
                        resolved.push((word.clone(), token.clone()));
                        token
                    }),
                };
                if let Some(token) = token {
                    rewritten.push_str(&token);
                    i = j;
                    continue;
                }
            }
        }
        rewritten.push(bytes[i]);
        i += 1;
    }
    Ok(rewritten)
}

// One ref → the path of its stored text. `None` = the ref names nothing (leave the token as is).
fn resolve(word: &str, export: &dyn Export) -> Option<std::path::PathBuf> {
    match export.path(word) {
        Ok(path) => Some(path),
        Err(e) => {
            log::warn(
                "shell",
                format!("the artifact reference #{word} did not resolve: {e:#}"),
            );
            None
        }
    }
}
