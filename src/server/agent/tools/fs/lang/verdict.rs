// What a language's parser, checker and test run answer: the neutral shapes every tool reads.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash as _, Hasher as _};
use std::sync::Mutex;

const PARSE_CACHE_CAP: usize = 32;

// What a parser said about a text it could not parse.
#[derive(Debug, Clone)]
pub(crate) struct Unparsed {
    // The line it pointed at, 1-based, in the text it was given.
    pub line: Option<usize>,

    // The column it pointed at, 1-based, when the parser gives one.
    pub column: Option<usize>,

    // What it said, in one line.
    pub message: String,
}

// One text's turn through a language's parser. The parser judges the text and never rewrites it: a text it accepts is written exactly as the caller handed it over.
#[derive(Debug, Clone)]
pub(crate) enum Outcome {
    // The text parses.
    Parsed,

    // The parser ran and said the text does not parse.
    Unparsed(Unparsed),

    // The parser never read the text: the project's own configuration excludes the path, so it carries no verdict either way.
    Skipped(String),

    // The turn was stopped: the parser was killed, and its answer means nothing.
    Stopped,
}

// What one unit's tests had to say about the tests a batch just wrote.
#[derive(Debug)]
pub(crate) enum Verdict {
    // Nothing was verified: no test was found, the tests do not compile, or the turn was stopped.
    Unchecked(String),

    // Every test that ran passed; `note` says what the run could not answer for.
    Passed { ran: usize, note: Option<String> },

    // At least one test failed, each with the file and line its panic named.
    Failed { faults: Vec<Fault>, summary: String },
}

// What a checker had to say about one unit after a batch wrote into it.
#[derive(Debug)]
pub(crate) enum Check {
    // Nothing was verified: the checker did not run, or the turn was stopped.
    Unchecked(String),

    // No errors and no warnings.
    Clean,

    // Every error first, then every warning, in the checker's own order.
    Faults {
        faults: Vec<Fault>,
        warns: Vec<Fault>,
    },
}

// One diagnostic, cut to what a model acts on.
#[derive(Debug, Clone)]
pub(crate) struct Fault {
    // The file, named the way its own unit names it.
    pub file: String,

    // The line it points at, 1-based.
    pub line: usize,

    // What went wrong.
    pub message: String,

    // What the checker suggests, its own words.
    pub helps: Vec<String>,
}

// Bounded process-wide cache for parser verdicts, keyed by text hash or `(context, hash)`.
pub(crate) struct ParseMemo<K = u64> {
    held: Mutex<Vec<(K, Outcome)>>,
}

impl<K: Eq> ParseMemo<K> {
    pub(crate) const fn new() -> Self {
        Self {
            held: Mutex::new(Vec::new()),
        }
    }

    // Return a cached verdict or compute it; only `Parsed` and `Unparsed` verdicts are remembered.
    pub(crate) fn get_or(&self, key: K, judge: impl FnOnce() -> Outcome) -> Outcome {
        {
            let guard = self
                .held
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if let Some((_, outcome)) = guard.iter().find(|(held, _)| *held == key) {
                return outcome.clone();
            }
        }
        let outcome = judge();
        if matches!(outcome, Outcome::Parsed | Outcome::Unparsed(_)) {
            let mut guard = self
                .held
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            while guard.len() >= PARSE_CACHE_CAP {
                guard.remove(0);
            }
            guard.push((key, outcome.clone()));
        }
        outcome
    }
}

// Content hash of a source text, used as a parse cache key.
pub(crate) fn hash_text(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}
