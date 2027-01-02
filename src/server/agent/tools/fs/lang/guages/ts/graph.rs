// The TypeScript facts for the graph: one file is one module, and every specifier it writes that lands inside the project is an edge.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::outline::{self, SUFFIXES};
use crate::server::agent::tools::fs::lang::ModuleGraph;
use crate::server::agent::tools::fs::lang::Row;
use crate::server::agent::tools::fs::lang::graph::{
    Around, Decl, Domain, Loader, RawEdge, Unit, view,
};
use crate::server::agent::tools::workspace::canonicalize_lenient;

pub(crate) static HUB: ModuleGraph = ModuleGraph {
    edges,
    unit_of: Some(unit_of),
    territory: Some(territory),
    interface: Some(interface),
    domain: Some(domain),
    view: Some(narrate),
    admits: None,
};

// The manifest files that mark a TypeScript project in one directory.
pub(crate) const MARKERS: &[&str] = &["package.json", "tsconfig.json"];

// Names one interface line lists before the rest fold into a count.
const LISTED: usize = 12;

// Past this many importers, `up` folds them by directory.
const GROUP_AT: usize = 200;

// Whether this path is one of this language's files, by the suffix its name ends in.
pub(super) fn sorts(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|suffix| SUFFIXES.iter().any(|s| s.eq_ignore_ascii_case(suffix)))
}

// The project a path belongs to: the nearest directory above it holding a manifest.
pub(super) fn project_root(path: &Path, loader: &Loader) -> Option<PathBuf> {
    let start = if loader.is_dir(path) {
        path.to_path_buf()
    } else {
        path.parent()?.to_path_buf()
    };
    start
        .ancestors()
        .find(|dir| MARKERS.iter().any(|mark| loader.is_file(&dir.join(mark))))
        .map(Path::to_path_buf)
}

// The search domain: the project root both ways. A specifier resolves from the file that writes it, and the project is where its importers stand.
fn domain(path: &Path, loader: &Loader) -> Option<Domain> {
    let path = canonicalize_lenient(path);
    let root = project_root(&path, loader)?;
    Some(Domain {
        tree: root.clone(),
        root,
    })
}

// Where a path belongs: one file is one module, named by its path from the project root.
fn unit_of(path: &Path, loader: &Loader) -> Option<Unit> {
    let path = canonicalize_lenient(path);
    if loader.is_dir(&path) || !sorts(&path) {
        return None;
    }
    let root = project_root(&path, loader)?;
    let name = path
        .strip_prefix(&root)
        .map(|rel| rel.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string_lossy().into_owned());
    Some(Unit {
        name,
        place: path.clone(),
        entry: Some(path),
    })
}

// What one module holds: the files its own text imports and that exist on disk.
fn territory(unit: &Unit, loader: &Loader) -> Vec<Decl> {
    let mut out: Vec<Decl> = Vec::new();
    for raw in edges(&unit.place, loader) {
        let Some(target) = raw.targets.first() else {
            continue;
        };
        let Some(child) = unit_of(target, loader) else {
            continue;
        };
        if out.iter().any(|held| held.unit.place == child.place) {
            continue;
        }
        out.push(Decl {
            unit: child,
            line: Some(raw.line),
            from: Some(unit.place.clone()),
            tags: vec!["module".to_string()],
        });
    }
    out
}

// What one module offers the rest of the project: every declaration it exports, as its own header reads.
fn interface(path: &Path, loader: &Loader) -> Vec<String> {
    let text = loader.read(path).unwrap_or_default();
    let table = loader.table(path, &text);
    let raw: Vec<&str> = text.lines().collect();
    let mut out: Vec<String> = Vec::new();
    for (at, line) in table.pieces() {
        if outline::shape(line).is_none() {
            continue;
        }
        let Some(exact) = line.exact.as_deref() else {
            continue;
        };
        let exported = raw
            .get(at)
            .is_some_and(|text| text.trim_start().starts_with("export"));
        let header = exact.split_whitespace().collect::<Vec<_>>().join(" ");
        if exported && !header.is_empty() && !out.contains(&header) {
            out.push(header);
        }
    }
    if out.len() > LISTED {
        let more = out.len() - LISTED;
        out.truncate(LISTED);
        out.push(format!("[+{more} more]"));
    }
    out
}

// Every specifier one text writes that lands inside the project, with the line it opens on.
fn edges(path: &Path, loader: &Loader) -> Vec<RawEdge> {
    let text = loader.read(path).unwrap_or_default();
    let Some(root) = project_root(path, loader) else {
        return Vec::new();
    };
    let Some(dir) = path.parent() else {
        return Vec::new();
    };
    let read = outline::read(&text, outline::is_jsx(path));
    let mut out: Vec<RawEdge> = Vec::new();
    for at in 0..read.len() {
        // A line inside a comment or a literal names no module, and one statement's names may stand lines above the module it names.
        if read.at(at).trim().is_empty() || !opens(read.at(at)) {
            continue;
        }
        let Some(wrote) = specifier(&statement(&read, at)) else {
            continue;
        };
        // A specifier that does not begin with `.` names a package: it is another project's file, and the graph never leaves this one.
        let targets = if wrote.starts_with('.') {
            resolve(dir, &root, &wrote, loader)
        } else {
            Vec::new()
        };
        out.push(RawEdge {
            line: at,
            symbols: leaf_of(&wrote),
            wrote,
            targets,
            via: Vec::new(),
            re_export: read.at(at).trim_start().starts_with("export"),
        });
    }
    out
}

// Whether a line opens a statement that may name a module: a specifier of its own, a binding, or a call it carries.
fn opens(code: &str) -> bool {
    let text = code.trim_start();
    if ["require(", "import("]
        .iter()
        .any(|call| text.contains(call))
    {
        return true;
    }
    ["import", "export", "const", "let", "var"]
        .iter()
        .any(|word| {
            text.strip_prefix(word)
                .is_some_and(|rest| rest.starts_with([' ', '\t', '{', '*', '(']))
        })
}

// One statement's text: the lines it opens on and every line it runs onto while a brace it opened still stands, each with the literals the scan kept.
fn statement(read: &outline::Read, at: usize) -> String {
    let mut joined = String::new();
    let mut depth = 0i32;
    for line in at..read.len() {
        if !joined.is_empty() {
            joined.push(' ');
        }
        joined.push_str(read.raw_at(line).trim());
        for ch in read.at(line).chars() {
            match ch {
                '{' => depth += 1,
                '}' => depth -= 1,
                _ => {}
            }
        }
        if depth <= 0 {
            break;
        }
    }
    joined
}

// The module one line names, when the line is a specifier: `import … from "a"`, `export … from "a"`, `import "a"`, `import("a")`, `require("a")`.
fn specifier(raw: &str) -> Option<String> {
    let text = raw.trim_start();
    let quoted = quotes(raw);
    if quoted.is_empty() {
        return None;
    }
    let head = text.split_whitespace().next().unwrap_or("");
    if matches!(head, "import" | "export") {
        if text.contains(" from ") || text.starts_with("export *") {
            return quoted.last().cloned();
        }
        // A side-effect import names its module as its own first and only argument.
        if head == "import" && text.len() > 6 && !text[6..].trim_start().starts_with('{') {
            return quoted.first().cloned();
        }
    }
    for call in ["require(", "import("] {
        if let Some(at) = text.find(call) {
            let after = &text[at + call.len()..];
            return quotes(after).first().cloned();
        }
    }
    None
}

// Every quoted string on one line, in the order it is written.
fn quotes(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut quote: Option<char> = None;
    let mut held = String::new();
    for ch in text.chars() {
        match quote {
            Some(close) if ch == close => {
                out.push(std::mem::take(&mut held));
                quote = None;
            }
            Some(_) => held.push(ch),
            None if ch == '\'' || ch == '"' || ch == '`' => quote = Some(ch),
            None => {}
        }
    }
    out
}

// The file a relative specifier lands on, when it stays inside the project: `./a`, `../b/c`, and the index file a folder answers with.
fn resolve(dir: &Path, root: &Path, wrote: &str, loader: &Loader) -> Vec<PathBuf> {
    let joined = canonicalize_lenient(&dir.join(wrote));
    if !joined.starts_with(root) {
        return Vec::new();
    }
    if loader.is_file(&joined) {
        return vec![joined];
    }
    let mut candidates: Vec<PathBuf> = Vec::new();
    for suffix in SUFFIXES {
        candidates.push(joined.with_extension(suffix.to_string()));
    }
    for suffix in SUFFIXES {
        candidates.push(joined.join(format!("index.{suffix}")));
    }
    for suffix in SUFFIXES {
        candidates.push(joined.with_extension(format!("d.{suffix}")));
    }
    candidates
        .into_iter()
        .map(|candidate| canonicalize_lenient(&candidate))
        .find(|candidate| loader.is_file(candidate))
        .into_iter()
        .collect()
}

// The name a specifier is called by where it is written: its own last segment, without the extension.
fn leaf_of(wrote: &str) -> Vec<String> {
    Path::new(wrote)
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .filter(|name| !name.is_empty() && name != "index")
        .into_iter()
        .collect()
}

// The neighbourhood as this language reads it: a module's own exports, the modules it imports, and who imports it.
pub(crate) fn narrate(around: &Around, _loader: &Loader, batch: &BTreeSet<PathBuf>) -> Vec<Row> {
    let base = around.base.as_path();
    let place = view::rel(base, &around.unit.place);
    let mut rows: Vec<Row> = vec![row(format!("--- module {place} ---"))];
    rows.push(row(format!(
        "interface ({}): {}",
        around.interface.len(),
        view::joined_all(&around.interface)
    )));
    if around.children.is_empty() {
        rows.push(row("down (0): none".to_string()));
    } else {
        rows.push(row(view::heading("down", around.children.len())));
        for child in &around.children {
            let mut line = format!(
                "  {} {}",
                view::rel(base, &child.unit.place),
                child.tags.join(" ")
            );
            if batch.contains(&child.unit.place) {
                line.push_str(" [body in this batch]");
            }
            rows.push(row(view::clip(line)));
        }
    }
    if around.outgoing.is_empty() {
        rows.push(row("out (0): none".to_string()));
    } else {
        rows.push(row(view::heading("out", around.outgoing.len())));
        for edge in &around.outgoing {
            rows.push(row(view::edge_line(base, edge)));
        }
    }
    let mut up: Vec<String> = Vec::new();
    if around.incoming.len() > GROUP_AT {
        up.extend(view::grouped(base, &around.incoming));
    } else {
        for edge in &around.incoming {
            up.push(format!("{}:{}", view::rel(base, &edge.at), edge.line + 1));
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
    rows.push(row(view::boundary_line(base, &around.boundary)));
    rows
}

fn row(text: String) -> Row {
    Row {
        heading: None,
        text: view::clip(text),
    }
}
