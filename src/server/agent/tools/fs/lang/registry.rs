// The language registry: the contract every tool asks, and the one list of languages.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{Value, json};

use crate::platform::stop::Stop;

use super::graph::{self, Around, Decl, Domain, Loader, RawEdge, Unit};
use super::table::{Line, Table};
use super::verdict::{Check, Outcome, Verdict};

// How one neighbourhood reads on screen.
type View = fn(&Around, &Loader, &BTreeSet<PathBuf>) -> Vec<Row>;

// What a language knows about its units and their edges. Only `edges` is required: with no edges there is no graph, and the other slots degrade one at a time.
pub(crate) struct ModuleGraph {
    // What one file reaches, already resolved to landing files.
    pub(crate) edges: fn(&Path, &Loader) -> Vec<RawEdge>,

    // The unit a file belongs to.
    pub(crate) unit_of: Option<fn(&Path, &Loader) -> Option<Unit>>,

    // The units one unit holds, and how the parent writes each.
    pub(crate) territory: Option<fn(&Unit, &Loader) -> Vec<Decl>>,

    // What a file exposes, one printable signature per line.
    pub(crate) interface: Option<fn(&Path, &Loader) -> Vec<String>>,

    // Where to look for whoever points at a unit.
    pub(crate) domain: Option<fn(&Path, &Loader) -> Option<Domain>>,

    // How to print one neighbourhood; the machine has a default.
    pub(crate) view: Option<View>,

    // Whether an edge naming a part of this unit admits it; `None` admits nothing when scoped.
    pub(crate) admits: Option<fn(&RawEdge, &BTreeSet<String>) -> bool>,
}

// One text's turn through the parser a language names: whether it parses, and what the parser said when it does not. The text is never rewritten.
pub(crate) type Parser = fn(&str, &Path, &Arc<Stop>) -> Outcome;

// One file's turn through the formatter a language names: the text as its own formatter would set it, or `None` when the formatter refused or was never found. Called once, at a commit.
pub(crate) type Formatter = fn(&str, &Path, &Arc<Stop>) -> Option<String>;

// What every language owes the tools: the files that mark its projects, the suffixes it answers to, its table, the answers about a piece, and the external tools it knows how to drive.
pub(crate) struct Language {
    // The name a fence or a file calls it by; the suffixes it claims answer to it too, neither case-sensitive.
    pub(crate) name: &'static str,

    // The directories this language calls its source wherever they stand: the layers that hold projects rather than files.
    pub(crate) dirs: &'static [&'static str],
    pub(crate) suffixes: &'static [&'static str],
    // The sorter, handed the path with the text: a language covering several file kinds reads the kind from the name.
    pub(crate) table: fn(&Path, &str) -> Table,
    pub(crate) shape: fn(&Line) -> Option<&str>,

    // The symbols it can index: `A::b` members and a name's own declarations; `None` when it names nothing.
    pub(crate) symbols: Option<&'static SymbolIndex>,

    // What it knows about units, edges and neighbourhoods; `None` when it has no module view.
    pub(crate) graph: Option<&'static ModuleGraph>,

    // Whether its files are source: they take the source budget and are read whole.
    pub(crate) source: bool,
    pub(crate) parse: Option<Parser>,

    // How it sets a text in its own style; `None` when it has no formatter, and a commit leaves its files alone.
    pub(crate) format: Option<Formatter>,
    pub(crate) check: Option<Checker>,
    pub(crate) test: Option<Tests>,

    // How it stains its own text; `None` when it knows no syntax, and every line stays plain.
    pub(crate) highlight: Option<&'static Highlight>,
}

// How one language indexes relations: given the whole crate's sources, it reads a query and answers the rows that declare what it names. A language's own affair, never the tool's.
pub(crate) struct SymbolIndex {
    // The rows a query answers, and the source indices they drew from.
    pub(crate) scan: fn(&[Source], &Path, &str, &Loader) -> Relation,
}

// One source a relation reads: its path, text and line table.
pub(crate) struct Source<'a> {
    pub(crate) path: &'a Path,
    pub(crate) text: &'a str,
    pub(crate) table: &'a Table,
}

// What a relation answered: the rows it read, and the source indices they drew from.
pub(crate) struct Relation {
    pub(crate) rows: Vec<Row>,
    pub(crate) used: Vec<usize>,
}

// One line of a relation's answer. A heading stands alone; every other row is a text line.
pub(crate) struct Row {
    pub(crate) heading: Option<String>,
    pub(crate) text: String,
}

// How one language's checker finds a build unit and asks it for its diagnostics.
pub(crate) struct Checker {
    // The unit a file belongs to; `None` when no unit holds it.
    pub(crate) unit: fn(&Path) -> Option<PathBuf>,

    // What a report calls that unit.
    pub(crate) title: fn(&Path) -> String,

    // How that unit names one of its files, so a diagnostic can be matched to a write.
    pub(crate) shown: fn(&Path, &Path) -> String,

    // Check one unit, given the files this batch wrote into it.
    pub(crate) run: fn(&Path, &[PathBuf], &Arc<Stop>) -> Check,
}

// The tests one file declares inside these 1-based line ranges, by name; the file's path is handed over, since a language whose tests live in files of their own reads the name.
type Find = fn(&Path, &str, &Table, &[(usize, usize)]) -> Vec<String>;

// How one language finds the tests a batch just wrote and runs those alone.
pub(crate) struct Tests {
    // The unit a file belongs to; `None` when no unit holds it.
    pub(crate) unit: fn(&Path) -> Option<PathBuf>,
    // What a report calls that unit.
    pub(crate) title: fn(&Path) -> String,
    // The tests this file declares inside these 1-based line ranges, by name.
    pub(crate) find: Find,
    // Run exactly these tests in that unit, given the files this batch wrote into it.
    pub(crate) run: fn(&Path, &[PathBuf], &[String], &Arc<Stop>) -> Verdict,
}

// The nine inks a span may take: the classes a fixed theme colors, and no others.
#[derive(Clone, Copy)]
pub(crate) enum Ink {
    Comment,
    Keyword,
    Function,
    String,
    Number,
    Type,
    Operator,
    Punctuation,
    Variable,
}

// One span of one line, in that line's own coordinates: UTF-16 units, half-open, the line ending never counted. Plain identifiers and whitespace are never named, so a front end paints only what an ink covers.
pub(crate) struct Stained {
    // The 1-based line it sits on.
    pub(crate) line: usize,
    pub(crate) from: usize,

    // One past its last unit.
    pub(crate) to: usize,
    pub(crate) ink: Ink,
}

// The runs of one text a reader draws as code: 1-based first and last line, inclusive.
pub(crate) type Runs = fn(&str) -> Vec<(usize, usize)>;

// How one language stains its own text
pub(crate) struct Highlight {
    pub(crate) scan: fn(&str, &Path) -> Vec<Stained>,

    pub(crate) runs: Option<Runs>,
}

impl Ink {
    // The word a memo carries for it.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Ink::Comment => "comment",
            Ink::Keyword => "keyword",
            Ink::Function => "function",
            Ink::String => "string",
            Ink::Number => "number",
            Ink::Type => "type",
            Ink::Operator => "operator",
            Ink::Punctuation => "punctuation",
            Ink::Variable => "variable",
        }
    }
}

impl Stained {
    // One span as a memo carries it: its line, its two edges, and its ink.
    pub(crate) fn json(&self) -> Value {
        json!([self.line, self.from, self.to, self.ink.word()])
    }
}

// Every span of one text as a memo carries it.
pub(crate) fn spans(stains: &[Stained]) -> Value {
    Value::Array(stains.iter().map(Stained::json).collect())
}

// The UTF-16 unit every char of one line starts at, and the line's own width after its last char: a char index maps to a front end's column by this.
pub(crate) fn units(line: &str) -> (Vec<usize>, usize) {
    let mut at = Vec::with_capacity(line.len() + 1);
    let mut width = 0;
    for ch in line.chars() {
        at.push(width);
        width += ch.len_utf16();
    }
    at.push(width);
    (at, width)
}

// Convert one 1-based line's char-indexed `(from, to, ink)` marks into UTF-16 column `Stained` spans.
pub(crate) fn stain_line(line: usize, raw: &str, marks: Vec<(usize, usize, Ink)>) -> Vec<Stained> {
    let (at, _) = units(raw);
    let last = at.len() - 1;
    marks
        .into_iter()
        .filter_map(|(from, to, ink)| {
            let (from, to) = (at[from.min(last)], at[to.min(last)]);
            (to > from).then_some(Stained {
                line,
                from,
                to,
                ink,
            })
        })
        .collect()
}

// Every sorted language, in the order a suffix meets them.
static LANGUAGES: &[&Language] = &[
    &super::guages::rust::LANGUAGE,
    &super::guages::go::LANGUAGE,
    &super::guages::python::LANGUAGE,
    &super::guages::pwsh::LANGUAGE,
    &super::guages::cp::LANGUAGE,
    &super::guages::web::LANGUAGE,
    &super::guages::sh::LANGUAGE,
    &super::guages::r::LANGUAGE,
    &super::guages::ts::LANGUAGE,
    &super::guages::notebook::LANGUAGE,
    &super::guages::markdown::LANGUAGE,
    &super::guages::json::LANGUAGE,
    &super::guages::toml::LANGUAGE,
    &super::guages::xml::LANGUAGE,
    &super::guages::yaml::LANGUAGE,
    &super::guages::sql::LANGUAGE,
    &super::guages::lua::LANGUAGE,
    &super::guages::typst::LANGUAGE,
    &super::guages::dockerfile::LANGUAGE,
    &super::guages::makefile::LANGUAGE,
    &super::guages::zig::LANGUAGE,
    &super::guages::php::LANGUAGE,
    &super::guages::ruby::LANGUAGE,
    &super::guages::proto::LANGUAGE,
    &super::guages::cmake::LANGUAGE,
    &super::guages::graphql::LANGUAGE,
    &super::guages::hcl::LANGUAGE,
    &super::guages::diff::LANGUAGE,
];

// The language that claims this path, by its suffix (case-insensitive) or well-known filename.
pub(crate) fn owner(path: &Path) -> Option<&'static Language> {
    let suffix = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if !suffix.is_empty()
        && let Some(lang) = LANGUAGES
            .iter()
            .copied()
            .find(|one| one.suffixes.iter().any(|s| s.eq_ignore_ascii_case(suffix)))
    {
        return Some(lang);
    }
    let file = path.file_name().and_then(|n| n.to_str())?;
    if file.eq_ignore_ascii_case("Dockerfile")
        || file.starts_with("Dockerfile.")
        || file.eq_ignore_ascii_case("Containerfile")
        || file.starts_with("Containerfile.")
    {
        return Some(&super::guages::dockerfile::LANGUAGE);
    }
    if matches!(file, "Makefile" | "makefile" | "GNUmakefile") {
        return Some(&super::guages::makefile::LANGUAGE);
    }
    if file.eq_ignore_ascii_case("CMakeLists.txt") {
        return Some(&super::guages::cmake::LANGUAGE);
    }
    if matches!(file, "Gemfile" | "Rakefile") {
        return Some(&super::guages::ruby::LANGUAGE);
    }
    None
}

// The graph knowledge this path's language supplies, when it has any.
pub(crate) fn module_graph(path: &Path) -> Option<&'static ModuleGraph> {
    owner(path)?.graph
}

// The suffixes of the language a module graph belongs to, for a walk that must not read foreign files.
pub(crate) fn suffixes(graph: &ModuleGraph) -> Option<&'static [&'static str]> {
    LANGUAGES
        .iter()
        .copied()
        .find(|one| one.graph.is_some_and(|owned| std::ptr::eq(owned, graph)))
        .map(|one| one.suffixes)
}

// The root a path is read against: the session's own directory, or the top-level directory under the temp dir that holds it.
pub(crate) fn root(cwd: &Path, path: &Path) -> PathBuf {
    let temp = temp();
    let path = crate::server::agent::tools::workspace::canonicalize_lenient(path);
    let Ok(rest) = path.strip_prefix(&temp) else {
        return crate::server::agent::tools::workspace::canonicalize_lenient(cwd);
    };
    let Some(first) = rest.components().next() else {
        return crate::server::agent::tools::workspace::canonicalize_lenient(cwd);
    };
    temp.join(first)
}

// Whether a path stands inside the source tree rooted at `root`: the root always does. Below the session's own root every level must show a claim of its own — its name is one a language claims, or it holds a file some sorter owns — so a home directory never explodes. Below a root in the temp dir nothing is judged by its contents, since that tree is not the session's to lay out: nesting goes on until a junk name ends it.
pub(crate) fn within(root: &Path, path: &Path, loader: &Loader) -> bool {
    let real = crate::server::agent::tools::workspace::canonicalize_lenient(root);
    let path = crate::server::agent::tools::workspace::canonicalize_lenient(path);
    let dir = if loader.is_dir(&path) {
        path
    } else {
        match path.parent() {
            Some(parent) => parent.to_path_buf(),
            None => return false,
        }
    };
    let Ok(rest) = dir.strip_prefix(&real) else {
        return false;
    };
    let judged = !foreign(&real);
    let mut at = real;
    for part in rest {
        at.push(part);
        if !opens(&at, judged, loader) {
            return false;
        }
    }
    true
}

// The temp dir, in the one path form every comparison here uses.
pub(crate) fn temp() -> PathBuf {
    crate::server::agent::tools::workspace::canonicalize_lenient(&crate::platform::env::temp_dir())
}

// Whether a root stands in the temp dir, which holds whatever a call put there rather than a tree the session laid out.
fn foreign(root: &Path) -> bool {
    root.starts_with(temp())
}

// Whether a directory is one the tree goes on into: a junk name ends every walk, an unjudged one takes whatever is not junk, and a judged one needs its name claimed for source or a sorter's own file lying in it.
fn opens(dir: &Path, judged: bool, loader: &Loader) -> bool {
    if dir
        .file_name()
        .is_some_and(|name| graph::loader::junk(&name.to_string_lossy()))
    {
        return false;
    }
    if !judged {
        return true;
    }
    if claim(dir) {
        return true;
    }
    loader
        .entries(dir)
        .iter()
        .any(|entry| !entry.dir && owner(&entry.path).is_some())
}

// Whether some language names this directory as one its source lives in.
fn claim(dir: &Path) -> bool {
    let Some(name) = dir.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    LANGUAGES.iter().any(|one| one.dirs.contains(&name))
}

// Every file under one directory that some sorter claims, recursively; junk skipped.
pub(crate) fn files(dir: &Path, loader: &Loader) -> Vec<PathBuf> {
    let real = crate::server::agent::tools::workspace::canonicalize_lenient(dir);
    let judged = !foreign(&real);
    let mut out = Vec::new();
    sweep(&real, judged, loader, &mut out);
    out.sort();
    out
}

fn sweep(dir: &Path, judged: bool, loader: &Loader, out: &mut Vec<PathBuf>) {
    for entry in loader.entries(dir).iter() {
        if entry.dir {
            if opens(&entry.path, judged, loader) {
                sweep(&entry.path, judged, loader, out);
            }
        } else if owner(&entry.path).is_some() {
            out.push(entry.path.clone());
        }
    }
}

// One file's line table: the sorter its suffix names, or every line as its own piece.
pub(crate) fn table(path: &Path, text: &str) -> Table {
    match owner(path) {
        Some(one) => (one.table)(path, text),
        None => Table::plain(text),
    }
}

// The parser this path's language names, if it names one.
pub(crate) fn parse(path: &Path) -> Option<Parser> {
    owner(path)?.parse
}

// The formatter this path's language names, if it names one: the one call a commit makes on a file's own text.
pub(crate) fn format(path: &Path) -> Option<Formatter> {
    owner(path)?.format
}

// The checker this path's language names, if it names one.
pub(crate) fn checker(path: &Path) -> Option<&'static Checker> {
    owner(path)?.check.as_ref()
}

// The test support this path's language names, if it names one.
pub(crate) fn tests(path: &Path) -> Option<&'static Tests> {
    owner(path)?.test.as_ref()
}

// The kind of piece this line opens, in its own language's word: `fn`, `impl`, `heading`, `fence`.
pub(crate) fn shape<'a>(table: &Table, line: &'a Line) -> Option<&'a str> {
    (table.language()?.shape)(line)
}

// The language a fence names: its own name or one of the suffixes it claims, neither case-sensitive.
pub(crate) fn named(text: &str) -> Option<&'static Language> {
    LANGUAGES.iter().copied().find(|one| {
        one.name.eq_ignore_ascii_case(text)
            || one
                .suffixes
                .iter()
                .any(|suffix| suffix.eq_ignore_ascii_case(text))
    })
}

// What this path's language stains in this whole text; nothing when it knows no syntax.
pub(crate) fn stains(path: &Path, text: &str) -> Vec<Stained> {
    match owner(path).and_then(|one| one.highlight) {
        Some(highlight) => (highlight.scan)(text, path),
        None => Vec::new(),
    }
}

// The memo payload a text's own stains make: every span when its language keeps every line as code, otherwise only the spans inside the runs that language hands over as code. One shape for every tool, and `None` where nothing is worth staining.
pub(crate) fn code_memo(path: &Path, text: &str) -> Option<String> {
    let highlight = owner(path)?.highlight?;
    let mut stains = (highlight.scan)(text, path);
    if let Some(runs) = highlight.runs {
        let code = runs(text);
        stains.retain(|span| {
            code.iter()
                .any(|(first, last)| (*first..=*last).contains(&span.line))
        });
    }
    if stains.is_empty() {
        return None;
    }
    let memo = json!({ "spans": spans(&stains) });
    Some(serde_json::to_string(&memo).expect("a memo of spans always serializes"))
}
