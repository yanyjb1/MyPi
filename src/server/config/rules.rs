//! Site rules for the web tool: where the file lives, what it says, and what stands in for it.
//!
//! The file sits in the config directory beside `config.yaml`. It is read once, when the
//! configuration is loaded: a file that cannot be read is reported there, not on first use.

use std::path::Path;

use serde::Deserialize;
use serde_json::json;

use super::builtin;
use super::notice::{ConfigNotice, warn_args};
use super::paths::ConfigPaths;

/// The file's name inside the config directory.
const FILE: &str = "web-rules.json";

// One page pattern, and the parts of that page which are its prose.
#[derive(Debug)]
pub struct Rule {
    // Precompiled regex matched against `host + path`; an invalid pattern matches nothing.
    regex: Option<regex::Regex>,
    keep: Vec<Part>,
}

#[derive(Debug, Deserialize)]
struct RawRule {
    #[serde(rename = "match")]
    matcher: String,
    keep: Vec<Part>,
}

impl From<RawRule> for Rule {
    fn from(raw: RawRule) -> Self {
        Self {
            regex: regex::Regex::new(&raw.matcher).ok(),
            keep: raw.keep,
        }
    }
}

/// One kept region: a selector, what to ignore in it, and what to read as plain text.
#[derive(Debug, Deserialize)]
pub struct Part {
    /// Searched from the page body; the first element it names is the region.
    selector: String,
    /// Ignored inside that region only: never read, never offered, and no other element moves.
    #[serde(default)]
    drop: Vec<String>,
    /// Read as text inside that region only, the whole subtree: never offered as a control.
    #[serde(default)]
    plaintify: Vec<String>,
}

// One entry of the manifest: a rule written in place, or a path to a file of them.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Entry {
    // Relative to the manifest's own directory, forward slashes only.
    Ref(String),
    Rule(RawRule),
}

// A file a manifest names: one array of rules, and no entries of its own.
#[derive(Debug, Deserialize)]
#[serde(transparent)]
struct Set(Vec<RawRule>);

/// The rules in force: the manifest with every set it names flattened in place.
#[derive(Debug)]
pub struct Rules(Vec<Rule>);

impl Rules {
    // The regions to keep for this page, in order, or nothing when no rule matches.
    pub fn regions(&self, host: &str, path: &str) -> &[Part] {
        let subject = format!("{host}{path}");
        self.0
            .iter()
            .find(|rule| rule.regex.as_ref().is_some_and(|re| re.is_match(&subject)))
            .map_or(&[], |rule| rule.keep.as_slice())
    }
}

impl Part {
    pub fn selector(&self) -> &str {
        &self.selector
    }

    pub fn drops(&self) -> &[String] {
        &self.drop
    }

    pub fn plaintify(&self) -> &[String] {
        &self.plaintify
    }
}

/// The rules in force. A machine without the file runs the built-in set (the tree writes it out at
/// bootstrap); a file that cannot be read is reported as a config notice and the built-in set
/// answers instead.
pub fn load(paths: &ConfigPaths, notices: &mut Vec<ConfigNotice>) -> Rules {
    let Some(root) = paths.global_root() else {
        return compiled_in();
    };
    let file = root.join(FILE);
    if !file.is_file() {
        return compiled_in();
    }
    match read(&file, notices) {
        Ok(rules) => rules,
        Err(problem) => {
            notices.push(warn_args(
                FILE,
                &file.display().to_string(),
                "config_unreadable",
                "builtin",
                json!({"detail": problem}),
            ));
            compiled_in()
        }
    }
}

/// One read of the manifest: unreadable text and unreadable JSON are the same answer. A set it
/// names that cannot be read is one notice and one hole, not a reason to lose the whole file.
fn read(file: &Path, notices: &mut Vec<ConfigNotice>) -> Result<Rules, String> {
    let text = std::fs::read_to_string(file).map_err(|e| e.to_string())?;
    let entries: Vec<Entry> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
    let dir = file.parent().unwrap_or(Path::new("."));
    let (rules, failed) = flatten(entries, |name| set(dir, name));
    for (name, problem) in failed {
        notices.push(warn_args(
            FILE,
            &name,
            "config_set_unreadable",
            "skipped",
            json!({"detail": problem}),
        ));
    }
    Ok(Rules(rules))
}

/// One file a manifest names, read from beside it.
fn set(dir: &Path, name: &str) -> Result<Set, String> {
    let text = std::fs::read_to_string(dir.join(name)).map_err(|e| e.to_string())?;
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

/// The manifest's entries in order, each set flattened in where it was named. A set that fails is
/// answered back as one hole; the rules around it still hold.
fn flatten(
    entries: Vec<Entry>,
    load_set: impl Fn(&str) -> Result<Set, String>,
) -> (Vec<Rule>, Vec<(String, String)>) {
    let mut out = Vec::new();
    let mut failed = Vec::new();
    for entry in entries {
        match entry {
            Entry::Rule(rule) => out.push(rule.into()),
            Entry::Ref(name) => match load_set(&name) {
                Ok(set) => out.extend(set.0.into_iter().map(Rule::from)),
                Err(problem) => failed.push((name, problem)),
            },
        }
    }
    (out, failed)
}

/// What a machine without the file starts from: the built-in manifest and every set it names, both
/// read from the binary. A name no set answers is a build error, not a page.
fn compiled_in() -> Rules {
    let text = builtin::read(FILE).expect("the built-in manifest is compiled in");
    let entries: Vec<Entry> =
        serde_json::from_str(text).expect("the built-in manifest parses: it is compiled in");
    let (rules, failed) = flatten(entries, compiled_set);
    if let Some((name, problem)) = failed.into_iter().next() {
        panic!("the built-in manifest names {name}, which the binary cannot answer: {problem}");
    }
    Rules(rules)
}

/// One compiled-in set by the name the built-in manifest uses.
fn compiled_set(name: &str) -> Result<Set, String> {
    let text = builtin::read(name).ok_or_else(|| "not compiled in".to_string())?;
    serde_json::from_str(text).map_err(|e| e.to_string())
}
