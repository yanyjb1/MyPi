// The compiled-in rule tables, one per shell dialect, each parsed once, plus the rule, arm, and question shapes.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::{Deserialize, Deserializer, de};

use super::super::atoms::Dialect;
use super::super::policy::Action;
use super::super::primitives::glob;

const POSIX: &str = include_str!("posix.yaml");
const PWSH: &str = include_str!("pwsh.yaml");

static POSIX_TABLE: OnceLock<Table> = OnceLock::new();
static PWSH_TABLE: OnceLock<Table> = OnceLock::new();

// One dialect's whole ruleset: engine conventions, per-command grammar, and rule rows.
pub(crate) struct Table {
    pub engine: Engine,
    pub spec: BTreeMap<String, Spec>,
    pub rows: Vec<Row>,
}

// Conventions every row leans on, kept out of the code so a new sink, vocabulary or path word is data.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Engine {
    #[serde(default)]
    pub null_sinks: Vec<String>,
    #[serde(default)]
    pub downloads: Vec<String>,
    #[serde(default)]
    pub shells: Vec<String>,
    #[serde(default)]
    pub read_only: Vec<String>,
    #[serde(default)]
    pub dangerous: Vec<String>,
    #[serde(default)]
    pub system_roots: Vec<String>,
    #[serde(default)]
    pub recursive_flags: Vec<String>,
    #[serde(default)]
    pub delete_flags: Vec<String>,
    #[serde(default)]
    pub exec_flags: Vec<String>,
    #[serde(default = "unknown_tier")]
    pub unknown: Action,
    #[serde(default = "fallback_id")]
    pub fallback_id: String,
}

fn unknown_tier() -> Action {
    Action::Allow
}

fn fallback_id() -> String {
    "unknown-command".to_string()
}

// One command's own grammar: whether it modifies another command, whether its first operand is a subcommand, and which flags swallow the next word.
#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Spec {
    #[serde(default)]
    pub wrap: bool,
    #[serde(default)]
    pub sub: bool,
    #[serde(default)]
    pub value: Vec<String>,
}

impl Spec {
    pub(crate) fn takes(&self, flag: &str) -> bool {
        self.value.iter().any(|f| f.eq_ignore_ascii_case(flag))
    }
}

// One rule row: its wire id, its default action, an optional wildcard template, and the arms it matches with.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Row {
    pub id: String,
    pub tier: Action,
    #[serde(default)]
    pub pattern: Option<String>,
    #[serde(default)]
    pub arm: Vec<Arm>,
}

// One match arm: every question, shape and predicate it sets must hold.
#[derive(Debug, Deserialize, Default)]
#[serde(deny_unknown_fields)]
pub(crate) struct Arm {
    #[serde(default)]
    pub asks: Vec<Ask>,
    #[serde(default)]
    pub shape: Vec<ShapeCheck>,
    #[serde(default)]
    pub predicate: Option<Predicate>,
    #[serde(default)]
    pub raw: Vec<Vec<String>>,
}

// One question about one column of the normalized command: any member, none, or the last one must match.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ask {
    pub slot: Slot,
    #[serde(default)]
    pub mode: Mode,
    #[serde(default)]
    pub of: Vec<String>,
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Slot {
    Wrap,
    Verb,
    Sub,
    Arg,
    Flag,
    Value,
    Pair,
    Dash,
    Redirect,
    Word,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    PipedIn,
    Heredoc,
    HasArgs,
    FromDownload,
    Shell,
    RedirectReal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ShapeCheck {
    pub kind: Shape,
    pub negated: bool,
}

impl<'de> Deserialize<'de> for ShapeCheck {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        let (negated, name) = match raw.strip_prefix('!') {
            Some(rest) => (true, rest),
            None => (false, raw.as_str()),
        };
        let kind = match name {
            "piped_in" => Shape::PipedIn,
            "heredoc" => Shape::Heredoc,
            "has_args" => Shape::HasArgs,
            "from_download" => Shape::FromDownload,
            "shell" => Shape::Shell,
            "redirect_real" => Shape::RedirectReal,
            other => {
                return Err(de::Error::unknown_variant(
                    other,
                    &[
                        "piped_in",
                        "heredoc",
                        "has_args",
                        "from_download",
                        "shell",
                        "redirect_real",
                    ],
                ));
            }
        };
        Ok(Self { kind, negated })
    }
}

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Predicate {
    SystemRoot,
    OutOfZone,
    RedirectOutOfZone,
    RmRecursive,
    MvOutOfZone,
    BulkDelete,
}

#[derive(Debug, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mode {
    #[default]
    Any,
    None,
    Last,
}

impl Arm {
    // An arm that reads the whole command line once rather than one atom.
    pub(crate) fn is_line(&self) -> bool {
        !self.raw.is_empty()
    }
}

impl Row {
    pub(crate) fn is_line(&self) -> bool {
        self.arm.iter().any(Arm::is_line)
    }
}

impl Table {
    pub(crate) fn line_rows(&self) -> impl Iterator<Item = &Row> {
        self.rows.iter().filter(|r| r.is_line())
    }

    pub(crate) fn atom_rows(&self) -> impl Iterator<Item = &Row> {
        self.rows
            .iter()
            .filter(|r| r.arm.iter().any(|a| !a.is_line()))
    }

    // Does any row in this table name this verb? A verb no row names falls through to the engine's unknown policy.
    pub(crate) fn knows_verb(&self, verb: &str) -> bool {
        self.rows.iter().any(|r| {
            r.arm.iter().any(|a| {
                a.asks
                    .iter()
                    .any(|q| q.slot == Slot::Verb && q.of.iter().any(|g| glob(g, verb, true)))
            })
        })
    }

    // Whether a redirect target is a harmless null sink rather than a real file write.
    pub(crate) fn null_sink(&self, target: &str) -> bool {
        self.engine
            .null_sinks
            .iter()
            .any(|s| s.eq_ignore_ascii_case(target))
    }

    // Whether this verb is one that only reads the machine.
    pub(crate) fn reads_only(&self, verb: &str) -> bool {
        self.engine
            .read_only
            .iter()
            .any(|v| v.eq_ignore_ascii_case(verb))
    }

    // Whether this verb hands a line to a shell interpreter.
    pub(crate) fn is_shell(&self, verb: &str) -> bool {
        self.engine
            .shells
            .iter()
            .any(|v| v.eq_ignore_ascii_case(verb))
    }

    // The declared grammar of one verb, or None when it follows the default one.
    pub(crate) fn grammar(&self, verb: &str) -> Option<&Spec> {
        self.spec.get(&verb.to_ascii_lowercase())
    }
}

// The table for one dialect: a table that fails to parse is a build error, never a silent fallback.
pub(crate) fn table(dialect: Dialect) -> &'static Table {
    match dialect {
        Dialect::Posix => POSIX_TABLE.get_or_init(|| parse(POSIX)),
        Dialect::Pwsh => PWSH_TABLE.get_or_init(|| parse(PWSH)),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    engine: Engine,
    #[serde(default)]
    spec: BTreeMap<String, Spec>,
    #[serde(default)]
    rule: Vec<Row>,
}

fn parse(text: &str) -> Table {
    let file: File = serde_yaml::from_str(text).expect("the compiled-in shell rules parse");
    Table {
        engine: file.engine,
        spec: file.spec,
        rows: file.rule,
    }
}

// Is this word a rule id either table declares? Tells a rule id from a command pattern in `audit.json`.
pub(crate) fn is_rule_id(entry: &str) -> bool {
    [Dialect::Posix, Dialect::Pwsh].iter().any(|d| {
        let table = table(*d);
        table.rows.iter().any(|r| r.id.eq_ignore_ascii_case(entry))
            || table.engine.fallback_id.eq_ignore_ascii_case(entry)
    })
}
