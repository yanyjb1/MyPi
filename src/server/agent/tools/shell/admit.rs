// The one way raw command text becomes a spawnable line: aliases, stored texts, then the guard.

use anyhow::{Result, bail};

use super::atoms::Dialect;
use super::{guard, segment};
use crate::platform::log;
use crate::platform::shell::Shell;
use crate::server::agent::tools::contract::audit::{AuditDecision, AuditRequest};
use crate::server::agent::tools::contract::env::{Aliases, Env};
use crate::server::agent::tools::contract::view::Export;
use crate::server::agent::tools::fs::lang::code_memo;

// A command that passed the gate, plus the rule ids the guard warned about and whether it only reads.
pub(crate) struct Admitted {
    pub cmd: String,
    pub warn: Option<String>,
    pub reads_only: bool,
}

// Alias expansion, `#<ref>` rewriting, then the guard on the final text.
pub(crate) fn admit(env: &Env, source: &str, raw: &str) -> Result<Admitted> {
    let shell = &env.defaults.shell.backend;
    let cmd = expand_alias(raw, &env.aliases);
    let cmd = rewrite_refs(&cmd, env.defaults.export.as_ref(), shell)?;
    if !shell.guarded() {
        return Ok(Admitted {
            cmd,
            warn: None,
            reads_only: false,
        });
    }
    let cwd = env.workspace.cwd();
    let dialect = Dialect::of(shell);
    let inspection = guard::inspect(env, &cmd);
    match inspection.verdict {
        guard::Verdict::Block(hits) => {
            let ids = guard::dedup_ids(&hits);
            bail!("denied: {ids}")
        }
        guard::Verdict::Warn(hits) => {
            if !env.defaults.audit_yourself {
                return Ok(Admitted {
                    cmd,
                    warn: Some(guard::dedup_ids(&hits)),
                    reads_only: false,
                });
            }
            let Some(auditor) = env.defaults.auditor.as_ref() else {
                let ids = guard::dedup_ids(&hits);
                bail!("audit required ({ids}), but no approval handler is attached");
            };
            let ids = guard::dedup_ids(&hits);
            let mut patterns: Vec<String> = Vec::new();
            for h in &hits {
                if let Some(p) = &h.pattern
                    && !patterns.contains(p)
                {
                    patterns.push(p.clone());
                }
            }
            let spans = code_memo(dialect.pseudo_path(), &cmd);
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
                AuditDecision::Allow => Ok(Admitted {
                    cmd,
                    warn: None,
                    reads_only: false,
                }),
                AuditDecision::Deny(Some(reason)) if !reason.trim().is_empty() => {
                    bail!("denied by user ({ids}): {}", reason.trim())
                }
                AuditDecision::Deny(_) => bail!("denied by user ({ids})"),
            }
        }
        guard::Verdict::Allow => Ok(Admitted {
            cmd,
            warn: None,
            reads_only: inspection.reads_only,
        }),
    }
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
