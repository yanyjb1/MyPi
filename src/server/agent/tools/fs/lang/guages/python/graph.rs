// Python's facts for the module graph: the project domain, packages as units, their members, exports and imports.
// Python's narration of one neighbourhood: exports, down, out, up, and how the names are gathered.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::outline;
use crate::server::agent::tools::fs::lang::graph::{
    Around, Child, Decl, Domain, Edge, Loader, RawEdge, Size, Unit, view,
};
use crate::server::agent::tools::fs::lang::{ModuleGraph, Row};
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

// How many `__init__.py` files one forwarded name is followed through.
const HOPS: usize = 3;

// A marker that names a project outright.
const STRONG: &[&str] = &["pyproject.toml", "setup.cfg", "setup.py"];

// A marker that hints at a project without claiming one: a stray requirement file must not outrank the project root above it.
const WEAK: &[&str] = &["requirements.txt"];

// The guard a type-only import sits behind.
const TYPING: &[&str] = &["if TYPE_CHECKING", "if typing.TYPE_CHECKING"];

// The nearest directory above a path that holds a marker of Python's own.
fn project_root(path: &Path, loader: &Loader) -> Option<PathBuf> {
    let start = if loader.is_dir(path) {
        path
    } else {
        path.parent()?
    };
    let marked = |marks: &[&str]| {
        start
            .ancestors()
            .find(|dir| marks.iter().any(|mark| loader.is_file(&dir.join(mark))))
            .map(Path::to_path_buf)
    };
    marked(STRONG)
        .or_else(|| marked(WEAK))
        .or_else(|| {
            start
                .ancestors()
                .find(|dir| loader.entry(&dir.join(".git")).is_some())
                .map(Path::to_path_buf)
        })
        .or_else(|| Some(start.to_path_buf()))
}

// Whether a directory is a package: it holds an `__init__.py`.
pub(super) fn is_pkg(dir: &Path, loader: &Loader) -> bool {
    loader.is_file(&dir.join("__init__.py"))
}

// Whether a directory is a package or holds packages of its own, so a parent knows it is not a leaf.
pub(super) fn has_pkg(dir: &Path, loader: &Loader) -> bool {
    loader
        .entries(dir)
        .iter()
        .any(|entry| entry.dir && is_pkg(&entry.path, loader))
}

// The directory a project's modules live under: `src` when it holds a package, the root otherwise.
fn tree_of(root: &Path, loader: &Loader) -> PathBuf {
    let src = root.join("src");
    if has_pkg(&src, loader) {
        src
    } else {
        root.to_path_buf()
    }
}

// The search domain: the project root, and the tree its modules live under. The root stays the project's own, whatever the tree is: the upward walk has to reach the repository it sits in.
fn domain(path: &Path, loader: &Loader) -> Option<Domain> {
    let path = canonicalize_lenient(path);
    let root = project_root(&path, loader)?;
    let tree = tree_of(&root, loader);
    // A project with no marker of its own and no package under `src` is the loose scripts of one directory: its tree is that directory, its root the repository it sits in.
    let tree = if tree == root && !has_marker(&root, loader) {
        loose_above(&path, &root, loader).unwrap_or(tree)
    } else {
        tree
    };
    Some(Domain { tree, root })
}

// Whether this directory names a project of its own.
fn has_marker(dir: &Path, loader: &Loader) -> bool {
    STRONG
        .iter()
        .chain(WEAK)
        .any(|mark| loader.is_file(&dir.join(mark)))
}

// The nearest directory at or above a path that holds Python files outright, up to the project root.
fn loose_above(path: &Path, root: &Path, loader: &Loader) -> Option<PathBuf> {
    let mut dir = path.parent();
    while let Some(at) = dir {
        if !at.starts_with(root) {
            break;
        }
        if loose(at, loader).is_some() {
            return Some(at.to_path_buf());
        }
        if at == root {
            break;
        }
        dir = at.parent();
    }
    None
}

// The tree a directory owns on its own, when no marker stands in it: a directory holding Python files outright.
fn loose(dir: &Path, loader: &Loader) -> Option<PathBuf> {
    let holds = loader
        .entries(dir)
        .iter()
        .any(|entry| !entry.dir && (entry.name.ends_with(".py") || entry.name.ends_with(".pyi")));
    holds.then(|| dir.to_path_buf())
}

// The dotted parts a path stands for: a directory's own name, or a module's whole chain with `__init__` dropped.
fn chain(path: &Path, tree: &Path, loader: &Loader) -> Option<Vec<String>> {
    let rel = path.strip_prefix(tree).ok()?;
    let mut parts: Vec<String> = rel
        .parent()
        .map(|dir| {
            dir.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    if loader.is_dir(path) {
        if let Some(name) = path.file_name() {
            parts.push(name.to_string_lossy().into_owned());
        }
    } else {
        let stem = rel.file_stem()?.to_string_lossy().into_owned();
        if stem != "__init__" {
            parts.push(stem);
        }
    }
    Some(parts)
}

// Where a path belongs in its project, as a unit. Directories answer too, so a parent can be found.
fn unit_of(path: &Path, loader: &Loader) -> Option<Unit> {
    let path = canonicalize_lenient(path);
    let dom = domain(&path, loader)?;
    let init = path.file_name().is_some_and(|name| name == "__init__.py");
    if !init && !loader.is_file(&path) {
        return None;
    }
    // An `__init__.py` is its package's entry, not a module of its own.
    let place = if init {
        path.parent()?.to_path_buf()
    } else {
        path.clone()
    };
    // A file outside the project's own tree, or a directory with no `__init__.py`, stands as its own unit: a test folder under a `src` layout deserves a module view like any other.
    let name = chain(&path, &dom.tree, loader).map(|parts| parts.join("."));
    let name = match name {
        Some(name) if !name.is_empty() => name,
        _ => path.file_stem()?.to_string_lossy().into_owned(),
    };
    Some(Unit {
        name,
        place,
        entry: Some(path),
    })
}

// The units a package holds: its subpackages and its module files.
fn territory(unit: &Unit, loader: &Loader) -> Vec<Decl> {
    if !loader.is_dir(&unit.place) {
        return Vec::new();
    }
    let Some(dom) = domain(&unit.place, loader) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in loader.entries(&unit.place).iter() {
        if entry.name == "__init__.py" || entry.name == "__pycache__" {
            continue;
        }
        let (place, tag) = if entry.dir {
            if !is_pkg(&entry.path, loader) {
                continue;
            }
            (entry.path.clone(), "pkg")
        } else if entry.name.ends_with(".py") || entry.name.ends_with(".pyi") {
            (entry.path.clone(), "mod")
        } else {
            continue;
        };
        let Some(parts) = chain(&place, &dom.tree, loader) else {
            continue;
        };
        out.push(Decl {
            unit: Unit {
                name: parts.join("."),
                entry: Some(if entry.dir {
                    place.join("__init__.py")
                } else {
                    place.clone()
                }),
                place,
            },
            line: None,
            from: None,
            tags: vec![tag.to_string()],
        });
    }
    out
}

// What a file exposes: its `__all__` when one is written out, its public top-level names otherwise.
fn interface(path: &Path, loader: &Loader) -> Vec<String> {
    let text = loader.read(path).unwrap_or_default();
    let scanned = outline::strip(&text);
    if let Some(names) = all_names(&scanned) {
        return names;
    }
    let mut out: Vec<String> = Vec::new();
    let init = path.file_name().is_some_and(|name| name == "__init__.py");
    for at in top_statements(&scanned) {
        let folded = fold(&scanned, at);
        if let Some((name, _)) = defined(&folded) {
            if !name.starts_with('_') {
                let line = signature(&folded);
                if !out.contains(&line) {
                    out.push(line);
                }
            }
            continue;
        }
        if init {
            continue;
        }
        if let Some(name) = constant(&folded)
            && !out.contains(&name)
        {
            out.push(name);
        }
    }
    if init {
        for name in forwarded(&scanned) {
            if !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

// The names a top-level `__all__` lists, when its value is written out as string literals.
fn all_names(scanned: &outline::Scanned) -> Option<Vec<String>> {
    let at = top_statements(scanned).into_iter().find(|at| {
        let folded = fold(scanned, *at);
        folded.starts_with("__all__")
            && folded
                .trim_start_matches("__all__")
                .trim_start()
                .starts_with('=')
    })?;
    let body = fold(scanned, at).split_once('=')?.1.trim().to_string();
    if !(body.starts_with('[') || body.starts_with('(')) || !body.ends_with([']', ')']) {
        return None;
    }
    let mut out: Vec<String> = Vec::new();
    let mut rest = body.as_str();
    while let Some(at) = rest.find(['"', '\'']) {
        let quote = rest[at..].chars().next()?;
        let tail = &rest[at + quote.len_utf8()..];
        let end = tail.find(quote)?;
        let name = &tail[..end];
        out.push(name.to_string());
        rest = &tail[end + quote.len_utf8()..];
        if rest.contains(['+', '*', '[']) {
            // A name built by other means is not a literal list this reads.
            return None;
        }
    }
    (!out.is_empty()).then_some(out)
}

// Every line at the file's own top level, outside a folded run.
fn top_statements(scanned: &outline::Scanned) -> Vec<usize> {
    (0..scanned.code.len())
        .filter(|at| {
            !scanned.carried.get(*at).copied().unwrap_or(false)
                && !scanned.code[*at].trim().is_empty()
                && scanned.code[*at].len() == scanned.code[*at].trim_start().len()
        })
        .collect()
}

// The top-level statements, and the imports an `if TYPE_CHECKING:` block holds.
fn imports(scanned: &outline::Scanned) -> Vec<usize> {
    let mut out = top_statements(scanned);
    let mut guard = false;
    for at in 0..scanned.code.len() {
        let code = scanned.code[at].trim_start();
        if scanned.carried.get(at).copied().unwrap_or(false) || code.trim().is_empty() {
            continue;
        }
        let depth = scanned.code[at].len() - code.len();
        if depth == 0 {
            guard = TYPING.iter().any(|head| code.starts_with(head));
            continue;
        }
        if guard && (code.starts_with("import ") || code.starts_with("from ")) {
            out.push(at);
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

// One statement's own text, folded over the lines it continues onto.
fn fold(scanned: &outline::Scanned, at: usize) -> String {
    let mut parts: Vec<&str> = Vec::new();
    let mut line = at;
    loop {
        parts.push(scanned.code[line].trim());
        let next = line + 1;
        if scanned.carried.get(next).copied() != Some(true) {
            break;
        }
        line = next;
    }
    parts.join(" ")
}

// The name a `def` or a `class` binds, and the word that opens it.
fn defined(folded: &str) -> Option<(String, &'static str)> {
    let folded = folded.trim();
    let (rest, kind) = folded
        .strip_prefix("async def ")
        .map(|rest| (rest, "async def"))
        .or_else(|| folded.strip_prefix("def ").map(|rest| (rest, "def")))
        .or_else(|| folded.strip_prefix("class ").map(|rest| (rest, "class")))?;
    let name: String = rest
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '_')
        .collect();
    (!name.is_empty()).then_some((name, kind))
}

// One definition's header as the interface prints it: its own words, the block's colon dropped.
fn signature(folded: &str) -> String {
    folded
        .trim()
        .trim_end_matches(':')
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

// The name of a top-level constant: a word in capitals, assigned.
fn constant(folded: &str) -> Option<String> {
    let (left, right) = folded.split_once('=')?;
    if right.starts_with('=') {
        return None;
    }
    let name = left.trim();
    if name.is_empty() || name.contains([' ', ':', '.']) {
        return None;
    }
    let mut letters = name.chars().filter(char::is_ascii_alphabetic);
    let first = letters.next()?;
    let caps = first.is_ascii_uppercase() && letters.all(|c| c.is_ascii_uppercase());
    caps.then(|| name.to_string())
}

// The public names an `__init__.py` forwards with a top-level `from … import …`.
fn forwarded(scanned: &outline::Scanned) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for at in top_statements(scanned) {
        let folded = fold(scanned, at);
        if !folded.starts_with("from ") {
            continue;
        }
        for name in imported(&folded) {
            if !name.starts_with('_') && !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

// The names a `from … import …` brings in, under the names they are bound to.
fn imported(folded: &str) -> Vec<String> {
    let Some((_, tail)) = folded.split_once(" import ") else {
        return Vec::new();
    };
    let tail = tail.trim();
    let inner = tail
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(tail);
    let mut out = Vec::new();
    for item in inner.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let name = item
            .rsplit_once(" as ")
            .map_or(item, |(_, alias)| alias.trim());
        if name.is_empty() || name == "*" {
            continue;
        }
        out.push(name.to_string());
    }
    out
}

// One file's imports: each name it brings in, resolved to the files it may land on.
fn edges(path: &Path, loader: &Loader) -> Vec<RawEdge> {
    let text = loader.read(path).unwrap_or_default();
    let Some(dom) = domain(path, loader) else {
        return Vec::new();
    };
    let scanned = outline::strip(&text);
    let init = path.file_name().is_some_and(|name| name == "__init__.py");
    let listed = all_names(&scanned).unwrap_or_default();
    // A name is resolved against the search roots Python itself would use: a package's file searches from the project tree, a loose script from its own folder upward.
    let roots = search_roots(path, &dom, loader);
    let mut out = Vec::new();
    for at in imports(&scanned) {
        let folded = fold(&scanned, at);
        let Some((level, module, names)) = use_of(&folded) else {
            continue;
        };
        for (name, wrote) in names {
            let mut targets: Vec<PathBuf> = Vec::new();
            let mut via: Vec<PathBuf> = Vec::new();
            if level == 0 {
                for root in &roots {
                    let found =
                        resolve(root, &module, name.as_deref(), &dom.tree, loader, &mut via);
                    if !found.is_empty() {
                        targets = found;
                        break;
                    }
                }
            } else if let Ok(package) = package_of(path, &dom.tree)
                && let Some(base) = absolute(&package, level, &module)
            {
                targets = resolve(
                    &dom.tree,
                    &base,
                    name.as_deref(),
                    &dom.tree,
                    loader,
                    &mut via,
                );
            }
            let forwards = init || name.as_ref().is_some_and(|name| listed.contains(name));
            out.push(RawEdge {
                line: at,
                wrote,
                symbols: name.into_iter().collect(),
                targets,
                via,
                re_export: forwards,
            });
        }
    }
    out
}

// The roots an absolute import is tried against, in the order Python searches them. A file inside a package searches from the project tree alone; a loose script searches from its own folder upward to that tree.
fn search_roots(path: &Path, dom: &Domain, loader: &Loader) -> Vec<PathBuf> {
    let inside = path
        .parent()
        .is_some_and(|dir| start_of_package(dir, loader).is_some());
    if inside {
        return vec![dom.tree.clone()];
    }
    let mut roots: Vec<PathBuf> = Vec::new();
    let mut dir = path.parent();
    while let Some(at) = dir {
        roots.push(at.to_path_buf());
        if at == dom.tree || !at.starts_with(&dom.tree) {
            break;
        }
        dir = at.parent();
    }
    if !roots.iter().any(|one| one == &dom.tree) {
        roots.push(dom.tree.clone());
    }
    roots
}

// The topmost directory of the package this file's own directory belongs to.
fn start_of_package(dir: &Path, loader: &Loader) -> Option<PathBuf> {
    let mut top = None;
    let mut at = Some(dir);
    while let Some(here) = at {
        if !is_pkg(here, loader) {
            break;
        }
        top = Some(here.to_path_buf());
        at = here.parent();
    }
    top
}

// The files one module path lands on from a search root, following a forwarded name a few hops.
fn resolve(
    root: &Path,
    base: &[String],
    symbol: Option<&str>,
    tree: &Path,
    loader: &Loader,
    via: &mut Vec<PathBuf>,
) -> Vec<PathBuf> {
    let mut targets = match symbol {
        Some(name) => {
            submodule(base, name, root, loader).unwrap_or_else(|| landing(base, root, loader))
        }
        None => landing(base, root, loader),
    };
    if let Some(symbol) = symbol {
        let mut reached: Vec<PathBuf> = Vec::new();
        for file in &targets {
            if let Some(land) = follow(tree, file, symbol, loader, via)
                && !reached.contains(&land)
            {
                reached.push(land);
            }
        }
        if !reached.is_empty() {
            targets = reached;
        }
    }
    targets
}

// A statement's own reading: its relative depth, its module path, and one entry per name it binds.
type Use = (usize, Vec<String>, Vec<(Option<String>, String)>);

fn use_of(folded: &str) -> Option<Use> {
    let folded = folded.trim();
    if let Some(rest) = folded.strip_prefix("import ") {
        let mut out = Vec::new();
        for item in rest.split(',') {
            let item = item.trim();
            if item.is_empty() {
                continue;
            }
            let (path, alias) = match item.rsplit_once(" as ") {
                Some((path, alias)) => (path.trim(), Some(alias.trim().to_string())),
                None => (item, None),
            };
            let segs: Vec<String> = path.split('.').map(str::to_string).collect();
            if segs.iter().any(String::is_empty) {
                continue;
            }
            // `import a.b` binds `a`, not `b`: the dotted name is what the statement names.
            let bound = alias.or_else(|| segs.first().cloned());
            out.push((bound, path.to_string()));
        }
        return Some((0, Vec::new(), out));
    }
    let rest = folded.strip_prefix("from ")?;
    let (head, tail) = rest.split_once(" import ")?;
    let head = head.trim();
    let level = head.chars().take_while(|c| *c == '.').count();
    let module: Vec<String> = head
        .trim_start_matches('.')
        .split('.')
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect();
    let inner = tail.trim();
    let inner = inner
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or(inner);
    let mut out = Vec::new();
    for item in inner.split(',') {
        let item = item.trim();
        if item.is_empty() || item == "*" {
            continue;
        }
        let name = item
            .rsplit_once(" as ")
            .map_or(item, |(_, alias)| alias.trim());
        if name.is_empty() || name == "*" {
            continue;
        }
        out.push((Some(name.to_string()), head.to_string()));
    }
    Some((level, module, out))
}

// The package a file belongs to, from the tree root.
fn package_of(path: &Path, tree: &Path) -> std::result::Result<Vec<String>, ()> {
    let rel = path.strip_prefix(tree).map_err(|_| ())?;
    Ok(rel
        .parent()
        .map(|dir| {
            dir.components()
                .map(|c| c.as_os_str().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default())
}

// A written module path as the path from the tree root; `None` when it climbs past the root.
fn absolute(package: &[String], level: usize, module: &[String]) -> Option<Vec<String>> {
    if level == 0 {
        return Some(module.to_vec());
    }
    let up = level - 1;
    if up > package.len() {
        return None;
    }
    let mut base = package[..package.len() - up].to_vec();
    base.extend(module.iter().cloned());
    Some(base)
}

// The files a module path may land on: a module, a stub, or the package's own entry.
fn landing(base: &[String], tree: &Path, loader: &Loader) -> Vec<PathBuf> {
    let at = base
        .iter()
        .fold(tree.to_path_buf(), |dir, part| dir.join(part));
    let mut out = Vec::new();
    for file in [at.with_extension("py"), at.with_extension("pyi")] {
        if loader.is_file(&file) {
            out.push(file);
        }
    }
    let entry = at.join("__init__.py");
    if loader.is_file(&entry) {
        out.push(entry);
    }
    out
}

// The files a submodule of one module path lands on, when the named thing is a module and not a name.
fn submodule(base: &[String], name: &str, tree: &Path, loader: &Loader) -> Option<Vec<PathBuf>> {
    let mut segs = base.to_vec();
    segs.push(name.to_string());
    let found = landing(&segs, tree, loader);
    (!found.is_empty()).then_some(found)
}

// Follow one name through the `__init__.py` files that forward it, up to a few hops.
fn follow(
    tree: &Path,
    file: &Path,
    symbol: &str,
    loader: &Loader,
    via: &mut Vec<PathBuf>,
) -> Option<PathBuf> {
    if !file.file_name().is_some_and(|name| name == "__init__.py") || via.len() >= HOPS {
        return Some(file.to_path_buf());
    }
    let Ok(package) = package_of(file, tree) else {
        return Some(file.to_path_buf());
    };
    let text = loader.read(file)?;
    let scanned = outline::strip(&text);
    for at in top_statements(&scanned) {
        let folded = fold(&scanned, at);
        if !folded.starts_with("from ") {
            continue;
        }
        let Some((level, module, names)) = use_of(&folded) else {
            continue;
        };
        if !names
            .iter()
            .any(|(name, _)| name.as_deref() == Some(symbol))
        {
            continue;
        }
        let Some(base) = absolute(&package, level, &module) else {
            continue;
        };
        let targets =
            submodule(&base, symbol, tree, loader).unwrap_or_else(|| landing(&base, tree, loader));
        let Some(land) = targets.into_iter().find(|path| path != file) else {
            continue;
        };
        via.push(file.to_path_buf());
        return follow(tree, &land, symbol, loader, via);
    }
    Some(file.to_path_buf())
}

// Past this many importers, `up` folds them by directory.
const GROUP_AT: usize = 200;

pub(crate) fn view(around: &Around, loader: &Loader, batch: &BTreeSet<PathBuf>) -> Vec<Row> {
    let base = around.base.as_path();
    let title = if around.unit.name.is_empty() {
        "project".to_string()
    } else {
        around.unit.name.clone()
    };
    let tag = if around.unit.entry.as_deref() == Some(around.file.as_path()) {
        "entry file"
    } else {
        "module"
    };
    let place = format!(
        "{}{}",
        view::rel(base, &around.unit.place),
        if loader.is_dir(&around.unit.place) {
            "/"
        } else {
            ""
        }
    );
    let mut rows: Vec<Row> = vec![row(format!("--- module {title} {place} · {tag} ---"))];
    rows.push(raw_row(format!(
        "exports ({}): {}",
        around.interface.len(),
        view::joined_all(&around.interface)
    )));
    if around.children.is_empty() {
        rows.push(row("down (0): none".to_string()));
    } else {
        rows.push(row(view::heading("down", around.children.len())));
        for child in &around.children {
            rows.push(raw_row(child_line(around, child, batch, loader)));
        }
    }

    let outgoing: Vec<&Edge> = around
        .outgoing
        .iter()
        .filter(|edge| !edge.re_export)
        .filter(|edge| {
            edge.to_file
                .as_ref()
                .is_none_or(|file| !view::within(&around.unit.place, file))
        })
        .collect();
    section(base, "out", &outgoing, &mut rows);

    let mut up: Vec<String> = Vec::new();
    if let Some(decl) = &around.declared_by
        && let Some(from) = decl.from.as_deref().or(decl.unit.entry.as_deref())
    {
        up.push(format!(
            "{} declares {}",
            view::rel(base, from),
            decl.tags.join(" ")
        ));
    }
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

fn raw_row(text: String) -> Row {
    Row {
        heading: None,
        text,
    }
}

fn row(text: String) -> Row {
    Row {
        heading: None,
        text: view::clip(text),
    }
}

fn section(base: &Path, label: &str, edges: &[&Edge], rows: &mut Vec<Row>) {
    if edges.is_empty() {
        rows.push(row(format!("{label} (0): none")));
        return;
    }
    rows.push(row(view::heading(label, edges.len())));
    for edge in edges {
        rows.push(row(view::edge_line(base, edge)));
    }
}

fn child_line(
    around: &Around,
    child: &Child,
    batch: &BTreeSet<PathBuf>,
    loader: &Loader,
) -> String {
    let label = match child.unit.place.strip_prefix(&around.unit.place) {
        Ok(rest) => rest.components().next().map_or_else(
            || child.unit.name.clone(),
            |c| c.as_os_str().to_string_lossy().into_owned(),
        ),
        Err(_) => child.unit.name.clone(),
    };
    let label = if loader.is_dir(&child.unit.place) {
        format!("{label}/")
    } else {
        label
    };
    let size = match child.size {
        Size::Files(n) => view::plural(n, "file"),
        Size::Lines(n) => format!("{n}L"),
        Size::Unknown => "?".to_string(),
    };
    let nested = loader.is_dir(&child.unit.place) && has_pkg(&child.unit.place, loader);
    let mut line = format!(
        "  {label} {size} {} {} exports ({}): {}",
        child.tags.join(" "),
        if nested { "hub" } else { "leaf" },
        child.interface.len(),
        view::joined_all(&child.interface),
    );
    if batch.contains(&child.unit.place) {
        line.push_str(" [body in this batch]");
    }
    let deps = deps_of(around, child, loader);
    if !deps.is_empty() {
        let _ = write!(line, " deps: {}", deps.join(", "));
    }
    line
}

// Which siblings this child reaches into, as the line prints them.
fn deps_of(around: &Around, child: &Child, loader: &Loader) -> Vec<String> {
    let home = if loader.is_dir(&child.unit.place) {
        child.unit.place.clone()
    } else {
        child
            .unit
            .place
            .parent()
            .map_or_else(|| around.unit.place.clone(), Path::to_path_buf)
    };
    let mut map: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for edge in &child.outgoing {
        let Some(to) = &edge.to_file else {
            continue;
        };
        let Ok(rest) = to.strip_prefix(&home) else {
            continue;
        };
        let Some(first) = rest.components().next() else {
            continue;
        };
        let mut name = first.as_os_str().to_string_lossy().into_owned();
        if rest.components().count() == 1 {
            name = name.strip_suffix(".py").map(str::to_string).unwrap_or(name);
        }
        let symbols = map.entry(name).or_default();
        for symbol in &edge.symbols {
            if !symbols.contains(symbol) {
                symbols.push(symbol.clone());
            }
        }
    }
    map.into_iter()
        .map(|(name, symbols)| {
            if symbols.len() == 1 && symbols[0] == name {
                name
            } else {
                format!("{} ({})", name, symbols.join(", "))
            }
        })
        .collect()
}

fn up_line(base: &Path, edge: &Edge) -> String {
    let mut line = format!(
        "{}:{} imports {}",
        view::rel(base, &edge.at),
        edge.line + 1,
        view::joined(&edge.symbols)
    );
    if let Some(via) = edge.via.first() {
        let _ = write!(line, " via {}", view::rel(base, via));
    }
    line
}

// The walk's own account: Python reads packages by directory, so there is nothing finer than that below.
fn scan_line(around: &Around) -> String {
    let boundary = &around.boundary;
    let up = if boundary.no_above {
        "none (this is the project root)".to_string()
    } else if boundary.complete {
        "project root (complete)".to_string()
    } else {
        match &boundary.stop {
            Some(dir) => format!("{} (budget)", view::rel(&around.base, dir)),
            None => "stopped".to_string(),
        }
    };
    format!(
        "[scan: up→{up} | down→this directory (packages by `__init__.py`) | {}, {} files]",
        view::plural(boundary.levels, "level"),
        boundary.files
    )
}
