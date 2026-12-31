// Shell safety classifier: the driver that splits one command line, runs every rule row of its dialect, and merges the verdict.

use std::path::Path;

use super::atoms::{Atom, Dialect, parse};
use super::cwd;
use super::pattern::{format_atom, format_site_paths, suggest};
use super::policy::{Action, resolve_custom, resolve_rule};
use super::rules::{Record, Row, Table, line_matches, table, verb_index};
use crate::server::agent::tools::contract::audit::AuditPolicy;
use crate::server::agent::tools::contract::env::Env;

// One classified hit: the rule that fired and the optional wildcard approval it suggests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RuleHit {
    pub rule_id: String,
    pub pattern: Option<String>,
}

// Classification verdict for one command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    Allow,
    Warn(Vec<RuleHit>),
    Block(Vec<RuleHit>),
}

// Classification result for one command line: its verdict and whether it is strictly read-only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Inspection {
    pub verdict: Verdict,
    pub reads_only: bool,
}

// Deduplicate rule ids while preserving first-seen order.
pub(crate) fn dedup_ids(hits: &[RuleHit]) -> String {
    let mut out: Vec<&str> = Vec::new();
    for h in hits {
        if !out.contains(&h.rule_id.as_str()) {
            out.push(h.rule_id.as_str());
        }
    }
    out.join("+")
}

// Shared entry point for `admit` and `alias`: canonicalizes zone, resolves policy, and classifies `command`.
pub(crate) fn inspect(env: &Env, command: &str) -> Inspection {
    let cwd = env.workspace.cwd();
    let zone = crate::platform::env::canonicalize(&cwd).unwrap_or_else(|_| cwd.clone());
    let dialect = Dialect::of(&env.defaults.shell.backend);
    let policy = env
        .defaults
        .auditor
        .as_ref()
        .map(|a| a.policy(env.session, "shell", &cwd))
        .unwrap_or_default();
    classify(command, &zone, dialect, &policy)
}

fn atom_reads(atom: &Atom, table: &'static Table) -> bool {
    if atom.redirects.iter().any(|r| !table.null_sink(r)) {
        return false;
    }
    let Some(vpos) = verb_index(&atom.words, table) else {
        // A lone redirection or a bare wrapper runs nothing this table can vouch for.
        return false;
    };
    if !table.reads_only(&super::primitives::verb_key(&atom.words[vpos])) {
        return false;
    }
    // A reader verb carrying delete or exec actions (e.g. `find . -delete`, `fd -x rm`) is not read-only.
    let engine = &table.engine;
    !atom.words[vpos + 1..].iter().any(|w| {
        engine
            .delete_flags
            .iter()
            .chain(engine.exec_flags.iter())
            .any(|f| f.eq_ignore_ascii_case(w))
    })
}

struct Collector<'a> {
    policy: &'a AuditPolicy,
    dialect: Dialect,
    table: &'static Table,
    blocked: Vec<RuleHit>,
    warned: Vec<RuleHit>,
}

impl<'a> Collector<'a> {
    fn new(policy: &'a AuditPolicy, dialect: Dialect, table: &'static Table) -> Self {
        Self {
            policy,
            dialect,
            table,
            blocked: Vec::new(),
            warned: Vec::new(),
        }
    }

    // One row matched: the policy layers decide whether it blocks, warns, or stays quiet.
    fn row(&mut self, row: &Row, atom_text: String, site: Option<&Record<'_>>) {
        let verb = site.map(|s| s.verb.as_str()).unwrap_or("");
        let action = resolve_rule(
            self.policy,
            &row.id,
            row.tier,
            &atom_text,
            verb,
            self.dialect.case_insensitive(),
        );
        let pattern = site.and_then(|s| suggest(s, row, self.dialect));
        self.push(action, row.id.clone(), pattern);
    }

    // A verb no row names: the engine's unknown tier, lifted to warn when the arguments carry a dangerous signal.
    fn unknown(&mut self, site: &Record<'_>) {
        if site.verb.is_empty() || self.table.knows_verb(&site.verb) {
            return;
        }
        let risky = site.tail.iter().any(|w| {
            self.table
                .engine
                .dangerous
                .iter()
                .any(|d| super::primitives::glob(d, w, true))
        });
        let base = self.table.engine.unknown;
        let default = match (base, risky) {
            (Action::Allow, true) => Action::Warn,
            (other, _) => other,
        };
        let id = self.table.engine.fallback_id.clone();
        let atom_text = format_atom(site.atom);
        let action = resolve_rule(
            self.policy,
            &id,
            default,
            &atom_text,
            &site.verb,
            self.dialect.case_insensitive(),
        );
        self.push(action, id, None);
    }

    // User-written `audit.json` entries that name a command shape rather than a rule id.
    fn custom(&mut self, atom: &Atom, verb: &str) {
        let atom_text = format_atom(atom);
        let ci = self.dialect.case_insensitive();
        let Some((action, entry)) = resolve_custom(self.policy, &atom_text, verb, ci) else {
            return;
        };
        self.push(action, entry, None);
    }

    fn push(&mut self, action: Action, rule_id: String, pattern: Option<String>) {
        let hit = RuleHit { rule_id, pattern };
        match action {
            Action::Block => self.blocked.push(hit),
            Action::Warn => self.warned.push(hit),
            Action::Allow => {}
        }
    }

    fn finish(mut self) -> Verdict {
        if !self.blocked.is_empty() {
            self.blocked.extend(self.warned);
            Verdict::Block(self.blocked)
        } else if !self.warned.is_empty() {
            Verdict::Warn(self.warned)
        } else {
            Verdict::Allow
        }
    }
}

// Classify one command line against the rule rows of its dialect. `zone` MUST be canonicalized by the caller.
pub(crate) fn classify(
    command: &str,
    zone: &Path,
    dialect: Dialect,
    policy: &AuditPolicy,
) -> Inspection {
    let table = table(dialect);
    let raw_lower = command.to_ascii_lowercase();
    let atoms = parse(command, dialect);
    let mut hits = Collector::new(policy, dialect, table);
    let mut secret_warn = false;
    for atom in &atoms {
        for word in atom.words.iter().chain(atom.redirects.iter()) {
            match crate::server::agent::tools::secrets::classify_word(word) {
                Some(crate::server::agent::tools::secrets::Level::Block) => {
                    return Inspection {
                        verdict: Verdict::Block(vec![RuleHit {
                            rule_id: "secret-file".to_string(),
                            pattern: None,
                        }]),
                        reads_only: false,
                    };
                }
                Some(crate::server::agent::tools::secrets::Level::Warn) => {
                    secret_warn = true;
                }
                None => {}
            }
        }
    }
    if secret_warn {
        hits.push(Action::Warn, "secret-file".to_string(), None);
    }

    let all_read_only = !atoms.is_empty() && atoms.iter().all(|atom| atom_reads(atom, table));
    if !all_read_only {
        for row in table.line_rows() {
            if row
                .arm
                .iter()
                .any(|a| a.is_line() && line_matches(a, &raw_lower))
            {
                hits.row(row, command.to_string(), None);
            }
        }
    }

    let mut saw_download = false;
    let mut dir = cwd::start(zone);
    for atom in &atoms {
        let site = Record::new(atom, saw_download, table, zone, dialect, &dir);

        for row in table.atom_rows() {
            if row.arm.iter().any(|a| !a.is_line() && site.matches(a)) {
                let uses_scope = row
                    .pattern
                    .as_deref()
                    .is_some_and(|p| p.contains("{scope}") || p.contains("{last_scope}"));
                let atom_text = if uses_scope {
                    format_site_paths(&site)
                } else {
                    format_atom(atom)
                };
                hits.row(row, atom_text, Some(&site));
            }
        }
        hits.unknown(&site);
        hits.custom(atom, &site.verb);
        dir = cwd::advance(&site.verb, &site.tail, dialect, &dir);
        saw_download = atom.piped_out
            && table
                .engine
                .downloads
                .iter()
                .any(|d| d.eq_ignore_ascii_case(&site.verb));
    }

    let verdict = hits.finish();
    let reads_only = matches!(verdict, Verdict::Allow) && all_read_only;
    Inspection {
        verdict,
        reads_only,
    }
}
