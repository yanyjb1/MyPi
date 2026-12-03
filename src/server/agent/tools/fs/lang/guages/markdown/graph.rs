// Markdown's facts for the graph: one note is one unit, and every note or file it names hangs under it.
// The references a Markdown text writes: wikilinks, relative links, and file names in code spans.
// The note's narration: what it names, the notes it gathers, and who names it.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::outline;
use crate::server::agent::tools::fs::lang::graph::{
    Around, Child, Decl, Domain, Edge, Loader, RawEdge, Size, Unit, view,
};
use crate::server::agent::tools::fs::lang::{self, ModuleGraph, Row};
use crate::server::agent::tools::workspace::canonicalize_lenient;

pub(crate) static HUB: ModuleGraph = ModuleGraph {
    edges,
    unit_of: Some(unit_of),
    territory: Some(territory),
    interface: Some(interface),
    domain: Some(domain),
    loose: Some(loose),
    view: Some(view),
};

// The suffixes of this language.
const NOTES: &[&str] = &[".md", ".markdown"];

// Whether a path is one of this language's notes.
pub(super) fn sorts(path: &Path) -> bool {
    let name = path.to_string_lossy().to_lowercase();
    NOTES.iter().any(|suffix| name.ends_with(suffix))
}

// The repository a note sits in: the nearest directory above it holding `.git`, or the note's own directory when the workspace is not a repository.
pub(super) fn repo_root(dir: &Path, loader: &Loader) -> PathBuf {
    let dir = canonicalize_lenient(dir);
    dir.ancestors()
        .find(|at| loader.entry(&at.join(".git")).is_some())
        .map_or_else(|| dir.clone(), Path::to_path_buf)
}

// A note is a file, and one file is one unit. Its name is the name other notes call it by: the stem.
fn unit_of(path: &Path, loader: &Loader) -> Option<Unit> {
    let path = canonicalize_lenient(path);
    if !loader.is_file(&path) || !sorts(&path) {
        return None;
    }
    Some(Unit {
        name: path.file_stem()?.to_string_lossy().into_owned(),
        place: path.clone(),
        entry: Some(path),
    })
}

// The trees a note is read against: the repository it sits in, and the note's own directory as the place its relative links start from.
pub(super) fn domain(path: &Path, loader: &Loader) -> Option<Domain> {
    let path = canonicalize_lenient(path);
    let start = if loader.is_dir(&path) {
        path
    } else {
        path.parent()?.to_path_buf()
    };
    let root = repo_root(&start, loader);
    Some(Domain { root, tree: start })
}

// The tree one directory owns on its own: a directory that holds a note outright and names no project of another language.
fn loose(dir: &Path, loader: &Loader) -> Option<PathBuf> {
    let holds = loader
        .entries(dir)
        .iter()
        .any(|entry| !entry.dir && sorts(&entry.path));
    holds.then(|| dir.to_path_buf())
}

// The notes and files this note names, one declaration each, tagged by what they are.
fn territory(unit: &Unit, loader: &Loader) -> Vec<Decl> {
    let mut out: Vec<Decl> = Vec::new();
    for raw in edges(&unit.place, loader) {
        let Some(target) = raw.targets.first() else {
            continue;
        };
        let Some(child) = unit_of(target, loader) else {
            continue;
        };
        if child.place == unit.place || out.iter().any(|held| held.unit.place == child.place) {
            continue;
        }
        let tag = if sorts(target) { "note" } else { "file" };
        out.push(Decl {
            unit: child,
            line: Some(raw.line),
            from: Some(unit.place.clone()),
            tags: vec![tag.to_string()],
        });
    }
    out
}

// What a note offers the rest of the workspace: the headings it writes, so a parent shows what a child is about without reading it.
fn interface(path: &Path, loader: &Loader) -> Vec<String> {
    let text = loader.read(path).unwrap_or_default();
    loader
        .table(path, &text)
        .pieces()
        .into_iter()
        .filter(|(_, line)| outline::shape(line) == Some("heading"))
        .filter_map(|(_, line)| line.exact.clone())
        .collect()
}

// Every reference this note writes, each candidate landing file its own edge: a name two notes share shows both, never the first alone.
fn edges(path: &Path, loader: &Loader) -> Vec<RawEdge> {
    let text = loader.read(path).unwrap_or_default();
    let mut out: Vec<RawEdge> = Vec::new();
    for one in read(path, &text, loader) {
        let targets = match lands(path, &one.wrote, loader) {
            Some(found) => vec![found],
            None if one.wrote.contains('/') => Vec::new(),
            None => by_name(loader, path, one.wrote.trim_end_matches(".md")),
        };
        let symbols: Vec<String> = one
            .anchor
            .as_deref()
            .map(|anchor| anchored(loader, &targets, anchor))
            .into_iter()
            .collect();
        let mut first = true;
        for target in targets {
            out.push(RawEdge {
                line: one.line,
                wrote: one.wrote.clone(),
                symbols: symbols.clone(),
                targets: vec![target],
                via: Vec::new(),
                re_export: false,
            });
            first = false;
        }
        if first {
            // Nothing on disk: the edge keeps what the note wrote, so a broken link still shows.
            out.push(RawEdge {
                line: one.line,
                wrote: one.wrote.clone(),
                symbols,
                targets: Vec::new(),
                via: Vec::new(),
                re_export: false,
            });
        }
    }
    out
}

// One reference's heading, with the line that heading opens on when the landing note carries it.
fn anchored(loader: &Loader, targets: &[PathBuf], anchor: &str) -> String {
    for target in targets {
        let Some(text) = loader.read(target) else {
            continue;
        };
        for (at, line) in loader.table(target, &text).pieces() {
            if outline::shape(line) != Some("heading") {
                continue;
            }
            let exact = line.exact.as_deref().unwrap_or("");
            if exact.trim_start_matches('#').trim() == anchor {
                return format!("{anchor} (line {})", at + 1);
            }
        }
    }
    anchor.to_string()
}

// How a reference was written: it decides what a name that lands nowhere means.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    // `[[note]]`: a note is named by its bare name, and the name is searched.
    Wiki,

    // `[text](path)`: a path relative to this document.
    Link,

    // `` `path/to/file.rs` ``: a file named only to be pointed at, so it must exist.
    Code,
}

// One reference as the text writes it.
pub(super) struct Ref {
    pub(super) line: usize,

    // What the text points at, as written, with a note's suffix dropped.
    pub(super) wrote: String,

    // The heading the reference names after `#`, when it names one.
    pub(super) anchor: Option<String>,
    pub(super) kind: Kind,
}

// Every reference this text writes outside its fenced code.
pub(super) fn read(path: &Path, text: &str, loader: &Loader) -> Vec<Ref> {
    let mut out: Vec<Ref> = Vec::new();
    let mut fenced: Option<(char, usize)> = None;
    for (at, line) in text.lines().enumerate() {
        if let Some((mark, run)) = fenced {
            if outline::closes(line, mark, run) {
                fenced = None;
            }
            continue;
        }
        if let Some((mark, run)) = outline::fence(line) {
            fenced = Some((mark, run));
            continue;
        }
        let start = out.len();
        spans(line, at, &mut out);

        // A code span's text is a file name or a specimen of syntax, never a live reference: it is blanked before the two syntax scans read the line.
        let prose = blank(line);
        wikis(&prose, at, &mut out);
        links(&prose, at, &mut out);
        let mut seen: Vec<(String, Kind)> = Vec::new();
        let fresh: Vec<Ref> = out
            .split_off(start)
            .into_iter()
            .filter(|one| {
                let key = (one.wrote.clone(), one.kind);
                !seen.contains(&key) && {
                    seen.push(key);
                    true
                }
            })
            .collect();
        out.extend(fresh);
    }
    // A code span names a file that must be there; the other two may name a note not written yet.
    out.retain(|one| one.kind != Kind::Code || lands(path, &one.wrote, loader).is_some());
    out
}

// One line with every code span's own text blanked. A backtick with no partner leaves the rest of the line alone.
fn blank(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else {
            break;
        };
        out.push_str(&rest[..open + 1]);
        out.extend(std::iter::repeat_n(' ', close));
        out.push('`');
        rest = &after[close + 1..];
    }
    out.push_str(rest);
    out
}

// The code spans on one line whose text names a file of a kind this build sorts.
fn spans(line: &str, at: usize, out: &mut Vec<Ref>) {
    let mut rest = line;
    while let Some(open) = rest.find('`') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('`') else {
            return;
        };
        let inner = &after[..close];
        rest = &after[close + 1..];

        if let Some(wrote) = code_path(inner) {
            out.push(Ref {
                line: at,
                wrote,
                anchor: None,
                kind: Kind::Code,
            });
        }
    }
}

// A code span's own text, when it names a file: no space, a `/` never a `\`, and a suffix a language claims.
fn code_path(inner: &str) -> Option<String> {
    let inner = inner.trim();
    if inner.is_empty() || inner.contains(char::is_whitespace) || inner.contains('\\') {
        return None;
    }
    lang::owner(Path::new(inner))?;
    Some(inner.to_string())
}

// `[[name]]`, `[[name|alias]]`, `[[name#Heading]]` and their embedded form, anywhere on one line.
fn wikis(line: &str, at: usize, out: &mut Vec<Ref>) {
    let mut rest = line;
    while let Some(open) = rest.find("[[") {
        let after = &rest[open + 2..];
        let Some(close) = after.find("]]") else {
            return;
        };
        let inner = &after[..close];
        rest = &after[close + 2..];
        let name = inner.split('|').next().unwrap_or(inner).trim();
        let (wrote, anchor) = split_anchor(name);

        if wrote.is_empty() {
            continue;
        }
        out.push(Ref {
            line: at,
            wrote,
            anchor,
            kind: Kind::Wiki,
        });
    }
}

// `[text](path)`: the target between `](` and the closing paren.
fn links(line: &str, at: usize, out: &mut Vec<Ref>) {
    let chars: Vec<char> = line.chars().collect();
    let mut at_char = 0usize;
    while at_char < chars.len() {
        if chars[at_char] != ']' || chars.get(at_char + 1) != Some(&'(') {
            at_char += 1;
            continue;
        }
        let start = at_char + 2;
        let mut end = start;
        while end < chars.len() && chars[end] != ')' {
            end += 1;
        }
        if end >= chars.len() {
            return;
        }
        let target: String = chars[start..end].iter().collect();
        at_char = end + 1;
        let target = target.trim();

        // A target carrying a title, or a scheme, names no file in this workspace.
        if target.contains(char::is_whitespace) || target.contains("://") {
            continue;
        }
        let (wrote, anchor) = split_anchor(target);

        if wrote.is_empty() {
            continue;
        }
        out.push(Ref {
            line: at,
            wrote,
            anchor,
            kind: Kind::Link,
        });
    }
}

// A reference's path and the heading it names after `#`, with a note's suffix dropped.
fn split_anchor(raw: &str) -> (String, Option<String>) {
    let (path, anchor) = match raw.split_once('#') {
        Some((path, anchor)) => (path, Some(anchor.trim())),
        None => (raw, None),
    };
    let trimmed = path.trim();
    let wrote = trimmed
        .strip_suffix(".md")
        .or_else(|| trimmed.strip_suffix(".markdown"))
        .unwrap_or(trimmed)
        .to_string();
    let anchor = anchor.filter(|one| !one.is_empty()).map(str::to_string);
    (wrote, anchor)
}

// Where a written path lands: read from this document's own directory, with a note's suffix understood when the text leaves it off.
pub(super) fn lands(path: &Path, wrote: &str, loader: &Loader) -> Option<PathBuf> {
    let dir = path.parent()?;
    let given = dir.join(wrote);
    [
        given.clone(),
        given.with_extension("md"),
        given.with_extension("markdown"),
    ]
    .into_iter()
    .find(|one| loader.is_file(one))
    .map(|one| canonicalize_lenient(&one))
}

// The notes a bare name may mean: every file of this language carrying that stem under the repository, so a name two notes share shows both.
pub(super) fn by_name(loader: &Loader, path: &Path, name: &str) -> Vec<PathBuf> {
    let Some(dir) = path.parent() else {
        return Vec::new();
    };
    let root = match domain(dir, loader) {
        Some(dom) => dom.root,
        None => dir.to_path_buf(),
    };
    loader
        .named(&root)
        .find(name)
        .iter()
        .filter(|one| sorts(one))
        .cloned()
        .collect()
}

// Past this many notes naming this one, `up` folds them by directory.
const GROUP_AT: usize = 200;

// How many headings a child note lists before the rest fold into a count.
const HEADINGS: usize = 6;

// How far a view's own line reaches before its tail is counted.
const WIDTH: usize = 400;

pub(crate) fn view(around: &Around, _loader: &Loader, batch: &BTreeSet<PathBuf>) -> Vec<Row> {
    let base = around.base.as_path();
    let mut rows: Vec<Row> = vec![row(format!(
        "--- note {} {} ---",
        around.unit.name,
        view::rel(base, &around.unit.place)
    ))];
    rows.push(row(format!(
        "headings ({}): {}",
        around.interface.len(),
        view::joined_all(&around.interface)
    )));
    if around.children.is_empty() {
        rows.push(row("down (0): none".to_string()));
    } else {
        rows.push(row(view::heading("down", around.children.len())));
        for child in &around.children {
            rows.push(row(child_line(base, child, batch)));
        }
    }
    section(base, "out", &around.outgoing, &mut rows);
    let mut up: Vec<String> = Vec::new();
    if around.incoming.len() > GROUP_AT {
        up.extend(view::grouped(base, &around.incoming));
    } else {
        for edge in &around.incoming {
            up.push(up_line(base, edge));
        }
    }
    if up.is_empty() {
        rows.push(row("up (0): none".to_string()));
    } else {
        rows.push(row(view::heading("up", up.len())));
        for line in up {
            rows.push(row(format!("  {line}")));
        }
    }
    rows.push(row(scan_line(around)));
    rows
}

fn row(text: String) -> Row {
    Row {
        heading: None,
        text: view::clip(text),
    }
}

fn section(base: &Path, label: &str, edges: &[Edge], rows: &mut Vec<Row>) {
    if edges.is_empty() {
        rows.push(row(format!("{label} (0): none")));
        return;
    }
    rows.push(row(view::heading(label, edges.len())));
    for edge in edges {
        rows.push(row(edge_line(base, edge)));
    }
}

// One note this document names: its path, its length, and the headings it opens with.
fn child_line(base: &Path, child: &Child, batch: &BTreeSet<PathBuf>) -> String {
    let mut line = format!(
        "  {} {}",
        view::rel(base, &child.unit.place),
        match child.size {
            Size::Lines(n) => format!("{n}L"),
            Size::Files(n) => view::plural(n, "file"),
            Size::Unknown => "?".to_string(),
        }
    );
    if batch.contains(&child.unit.place) {
        line.push_str(" [body in this batch]");
    }
    if !child.interface.is_empty() {
        let shown: Vec<String> = child.interface.iter().take(HEADINGS).cloned().collect();
        let _ = write!(line, "  {}", shown.join(" | "));
        if child.interface.len() > HEADINGS {
            let _ = write!(line, " [+{} more]", child.interface.len() - HEADINGS);
        }
    }
    clip(line)
}

// One out edge: the file it lands on, or the path the note wrote when nothing is there.
fn edge_line(base: &Path, edge: &Edge) -> String {
    let mut line = match &edge.to_file {
        Some(file) => format!(
            "  {}:{} -> {}",
            view::rel(base, &edge.at),
            edge.line + 1,
            view::rel(base, file)
        ),
        None => format!(
            "  {}:{} -> {}  (missing)",
            view::rel(base, &edge.at),
            edge.line + 1,
            edge.wrote
        ),
    };
    if !edge.symbols.is_empty() {
        let _ = write!(line, "  #{}", view::joined(&edge.symbols));
    }
    clip(line)
}

// One note naming this one.
fn up_line(base: &Path, edge: &Edge) -> String {
    let mut line = format!("{}:{}", view::rel(base, &edge.at), edge.line + 1);
    if !edge.symbols.is_empty() {
        let _ = write!(line, " names #{}", view::joined(&edge.symbols));
    }
    clip(line)
}

// The walk's own account: a note reaches the repository root and no further.
fn scan_line(around: &Around) -> String {
    let boundary = &around.boundary;
    let up = if boundary.no_above {
        "none (this is the repository root)"
    } else if boundary.complete {
        "repository root (complete)"
    } else {
        "budget"
    };
    format!(
        "[scan: up->{up} | down->the notes this one names | {}, {} files]",
        view::plural(boundary.levels, "level"),
        boundary.files
    )
}

fn clip(text: String) -> String {
    let count = text.chars().count();
    if count <= WIDTH {
        return text;
    }
    let cut = text
        .char_indices()
        .nth(WIDTH)
        .map_or(text.len(), |(at, _)| at);
    format!("{}[+{}]", &text[..cut], count - WIDTH)
}
