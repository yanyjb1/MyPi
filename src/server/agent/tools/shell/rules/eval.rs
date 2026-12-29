// One atomic command normalized into fixed columns, and the matcher that answers a rule's questions about them.

use std::path::Path;

use super::super::atoms::{Atom, Dialect};
use super::super::cwd::{self, Cwd};
use super::super::primitives::{self, glob};
use super::data::{Arm, Ask, Mode, Predicate, Shape, Slot, Spec, Table};

// One atom taken apart into the columns a rule may ask about.
pub(crate) struct Record<'a> {
    pub atom: &'a Atom,
    pub wraps: Vec<String>,
    pub verb: String,
    pub sub: Option<&'a str>,
    pub first: Option<&'a str>,
    pub flags: Vec<String>,
    pub raw_flags: Vec<&'a str>,
    pub values: Vec<&'a str>,
    pub pairs: Vec<String>,
    pub positional: Vec<&'a str>,
    pub dash: Vec<&'a str>,
    pub redirects: Vec<&'a str>,
    pub tail: Vec<&'a str>,
    pub from_download: bool,
    pub table: &'static Table,
    pub zone: &'a Path,
    pub dir: Cwd,
    pub dialect: Dialect,
}

impl<'a> Record<'a> {
    pub(crate) fn new(
        atom: &'a Atom,
        from_download: bool,
        table: &'static Table,
        zone: &'a Path,
        dialect: Dialect,
        dir: &Cwd,
    ) -> Self {
        let (vpos, wraps) = scan_prefix(&atom.words, table);
        let verb = vpos
            .map(|i| primitives::verb_key(&atom.words[i]))
            .unwrap_or_default();
        // A bare wrapper or a lone redirection has no verb: everything after the head word is the tail.
        let raw_tail: &[String] = match vpos {
            Some(i) => &atom.words[i + 1..],
            None => atom.words.get(1..).unwrap_or(&[]),
        };
        let grammar = table.grammar(&verb);
        let parts = split_tail(raw_tail, grammar);
        let first = parts.positional.first().copied();
        let mut positional = parts.positional;
        let sub = match grammar.is_some_and(|g| g.sub) && !positional.is_empty() {
            true => Some(positional.remove(0)),
            false => None,
        };
        Self {
            atom,
            wraps,
            verb,
            sub,
            first,
            flags: parts.names,
            raw_flags: parts.raw,
            values: parts.values,
            pairs: parts.pairs,
            positional,
            dash: parts.dash,
            redirects: atom.redirects.iter().map(String::as_str).collect(),
            tail: raw_tail.iter().map(String::as_str).collect(),
            from_download,
            table,
            zone,
            dir: dir.clone(),
            dialect,
        }
    }

    pub(crate) fn ci(&self) -> bool {
        self.dialect.case_insensitive()
    }

    // Does this arm hold for this atom?
    pub(crate) fn matches(&self, arm: &Arm) -> bool {
        let ci = self.ci();
        arm.asks.iter().all(|ask| self.ask(ask, ci))
            && arm.shape.iter().all(|s| self.shape(s.kind) != s.negated)
            && arm.predicate.is_none_or(|p| self.predicate(p))
    }

    // One column question: pick the column, then ask whether any, none, or the last member matches.
    fn ask(&self, ask: &Ask, ci: bool) -> bool {
        let hit = |text: &str| ask.of.iter().any(|g| glob(g, text, ci));
        let empty: &[&str] = &[];
        match ask.slot {
            Slot::Verb => holds(&[self.verb.as_str()], ask, &hit),
            Slot::Sub => match self.sub {
                Some(s) => holds(&[s], ask, &hit),
                None => holds(empty, ask, &hit),
            },
            Slot::Wrap => holds(&self.wraps, ask, &hit),
            Slot::Arg => holds(&self.positional, ask, &hit),
            Slot::Flag => holds(&self.flags, ask, &hit),
            Slot::Value => holds(&self.values, ask, &hit),
            Slot::Pair => holds(&self.pairs, ask, &hit),
            Slot::Dash => holds(&self.dash, ask, &hit),
            Slot::Redirect => holds(&self.redirects, ask, &hit),
            Slot::Word => holds(&self.tail, ask, &hit),
        }
    }

    // One named shape fact about the atom.
    fn shape(&self, kind: Shape) -> bool {
        match kind {
            Shape::PipedIn => self.atom.piped_in,
            Shape::Heredoc => self.atom.has_heredoc,
            Shape::HasArgs => !self.tail.is_empty(),
            Shape::FromDownload => self.from_download && self.atom.piped_in,
            Shape::Shell => self.table.is_shell(&self.verb),
            Shape::RedirectReal => self.redirects.iter().any(|r| !self.table.null_sink(r)),
        }
    }

    // One named predicate: the judgements that need real paths rather than the command's wording.
    fn predicate(&self, pred: Predicate) -> bool {
        match pred {
            Predicate::SystemRoot => self
                .tail
                .iter()
                .any(|t| !t.starts_with('-') && self.is_root(t)),
            Predicate::OutOfZone => self.tail.iter().any(|t| {
                !t.starts_with('-')
                    && !self.is_root(t)
                    && cwd::escapes_zone(t, &self.dir, self.zone)
            }),
            Predicate::RedirectOutOfZone => self
                .redirects
                .iter()
                .any(|r| !self.table.null_sink(r) && cwd::escapes_zone(r, &self.dir, self.zone)),
            Predicate::RmRecursive => self.rm_recursive(),
            Predicate::MvOutOfZone => {
                let targets = self.path_args();
                targets.len() >= 2
                    && targets
                        .iter()
                        .any(|t| cwd::escapes_zone(t, &self.dir, self.zone))
            }
            Predicate::BulkDelete => self.bulk_delete(),
        }
    }

    // Whether a tail token, once made absolute, names a machine root.
    fn is_root(&self, token: &str) -> bool {
        let roots = &self.table.engine.system_roots;
        self.resolved(token)
            .is_some_and(|p| cwd::is_system_root(&p, roots))
    }

    // A tail token resolved against the effective directory; `None` when a relative token sits on a tainted one.
    fn resolved(&self, token: &str) -> Option<String> {
        match self.dir {
            Cwd::Known(ref base) => Some(
                cwd::resolve_lexical(base, token)
                    .to_string_lossy()
                    .into_owned(),
            ),
            Cwd::Tainted if cwd::is_absolute(token) => Some(token.to_string()),
            Cwd::Tainted => None,
        }
    }

    // Operands, including those after `--`, as the predicates see them.
    fn path_args(&self) -> Vec<&'a str> {
        self.positional
            .iter()
            .chain(self.dash.iter())
            .copied()
            .collect()
    }

    // A recursive delete whose every target stays inside the licensed zones.
    fn rm_recursive(&self) -> bool {
        let targets = self.path_args();
        let engine = &self.table.engine;
        let recursive = self
            .flags
            .iter()
            .any(|f| engine.recursive_flags.iter().any(|r| glob(r, f, true)));
        !targets.is_empty()
            && recursive
            && targets
                .iter()
                .all(|t| !self.is_root(t) && !cwd::escapes_zone(t, &self.dir, self.zone))
    }

    // `find` / `fd` rooted outside the zone with a delete action attached.
    fn bulk_delete(&self) -> bool {
        let rooted = self
            .path_args()
            .iter()
            .any(|r| cwd::escapes_zone(r, &self.dir, self.zone));
        if !rooted {
            return false;
        }
        let engine = &self.table.engine;
        let flagged = self.tail.iter().any(|t| {
            engine
                .delete_flags
                .iter()
                .any(|d| d.eq_ignore_ascii_case(t))
        });
        let exec_rm = self.tail.windows(2).any(|w| {
            engine
                .exec_flags
                .iter()
                .any(|f| f.eq_ignore_ascii_case(w[0]))
                && (w[1].eq_ignore_ascii_case("rm") || w[1].to_ascii_lowercase().starts_with("rm,"))
        });
        flagged || exec_rm
    }
}

// Does any, none, or the last member of a column match one of the question's patterns?
fn holds<S: AsRef<str>>(list: &[S], ask: &Ask, hit: &impl Fn(&str) -> bool) -> bool {
    let one = |x: &S| hit(x.as_ref());
    match ask.mode {
        Mode::Any => list.iter().any(one),
        Mode::None => !list.iter().any(one),
        Mode::Last => list.last().is_some_and(one),
    }
}

// The verb's position in the word list, skipping leading modifiers with their flags and values, absent flags and env assignments.
pub(crate) fn verb_index(words: &[String], table: &Table) -> Option<usize> {
    scan_prefix(words, table).0
}

fn scan_prefix(words: &[String], table: &Table) -> (Option<usize>, Vec<String>) {
    let mut wraps: Vec<String> = Vec::new();
    let mut i = 0usize;
    while i < words.len() {
        let word = words[i].as_str();
        let key = primitives::verb_key(word);
        match table.grammar(&key) {
            Some(spec) if spec.wrap => {
                wraps.push(key);
                i += 1;
                while i < words.len() && words[i].starts_with('-') && words[i] != "--" {
                    i += if spec.takes(&words[i]) { 2 } else { 1 };
                }
            }
            Some(_) => return (Some(i), wraps),
            None if word.starts_with('-') || word.contains('=') => i += 1,
            None => return (Some(i), wraps),
        }
    }
    (None, wraps)
}

// The pieces of one verb's tail: normalized flag names, raw flag tokens, flag values, flag-value pairs, operands, and words after `--`.
struct Parts<'a> {
    names: Vec<String>,
    raw: Vec<&'a str>,
    values: Vec<&'a str>,
    pairs: Vec<String>,
    positional: Vec<&'a str>,
    dash: Vec<&'a str>,
}

fn split_tail<'a>(tail: &'a [String], grammar: Option<&Spec>) -> Parts<'a> {
    let mut parts = Parts {
        names: Vec::new(),
        raw: Vec::new(),
        values: Vec::new(),
        pairs: Vec::new(),
        positional: Vec::new(),
        dash: Vec::new(),
    };
    let mut after_sep = false;
    let mut i = 0usize;
    while i < tail.len() {
        let word = tail[i].as_str();
        if !after_sep && word == "--" {
            after_sep = true;
            i += 1;
            continue;
        }
        if !after_sep && word.starts_with('-') && word.len() > 1 {
            parts.raw.push(word);
            if grammar.is_some_and(|g| g.takes(word)) {
                parts.names.push(word.to_string());
                if let Some(value) = tail.get(i + 1) {
                    parts.raw.push(value.as_str());
                    parts.values.push(value.as_str());
                    parts.pairs.push(format!("{word} {value}"));
                    i += 2;
                } else {
                    i += 1;
                }
                continue;
            }
            // A single-dash word of up to three letters is a short cluster: -ec means -e and -c.
            if !word.starts_with("--")
                && word.len() <= 4
                && word[1..].chars().all(|c| c.is_ascii_alphabetic())
            {
                for c in word[1..].chars() {
                    parts.names.push(format!("-{c}"));
                }
            } else {
                parts.names.push(word.to_string());
            }
            i += 1;
            continue;
        }
        if after_sep {
            parts.dash.push(word);
        } else {
            parts.positional.push(word);
        }
        i += 1;
    }
    parts
}

// A statement-position arm reads no atom: every group must have one substring present in the whole line.
pub(crate) fn line_matches(arm: &Arm, raw_lower: &str) -> bool {
    arm.raw.iter().all(|group| {
        group
            .iter()
            .any(|s| raw_lower.contains(&s.to_ascii_lowercase()))
    })
}
