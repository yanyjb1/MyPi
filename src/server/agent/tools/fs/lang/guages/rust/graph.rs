// Rust's facts for the module graph: units, declarations, exports, and the edges between files.
// Rust's narration of one neighbourhood: exports, down, out, up, and where the scan stopped.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use super::outline;
use crate::server::agent::tools::fs::lang::graph::{
    Around, Child, Decl, Domain, Edge, Loader, RawEdge, Size, Unit, view,
};
use crate::server::agent::tools::fs::lang::{self, ModuleGraph, Row, Table};
use crate::server::agent::tools::workspace::canonicalize_lenient;

pub(crate) static HUB: ModuleGraph = ModuleGraph {
    edges,
    unit_of: Some(unit_of),
    territory: Some(territory),
    interface: Some(interface),
    domain: Some(domain),
    view: Some(view),
    admits: None,
};

// Where a path belongs in its crate, as a unit. Directories answer too, so a parent can be found.
fn unit_of(path: &Path, loader: &Loader) -> Option<Unit> {
    let path = canonicalize_lenient(path);
    let root = crate_root(&path, loader)?;
    let src = root.join("src");
    let rel = path.strip_prefix(&src).ok()?;
    if loader.is_dir(&path) {
        let chain = parts_of(rel);
        let entry = hub_of(&path, &src, loader);
        return Some(Unit {
            name: chain.join("::"),
            place: path,
            entry,
        });
    }
    let stem = rel.file_stem()?.to_string_lossy().into_owned();
    let parent = rel.parent().unwrap_or_else(|| Path::new(""));
    let mut chain = parts_of(parent);
    let mut dir = src.join(parent);
    let root_hub = chain.is_empty() && (stem == "lib" || stem == "main");
    if stem != "mod" && !root_hub {
        // A dual-track hub: `x.rs` beside an `x/` directory owns the directory's files.
        let child = dir.join(&stem);
        if loader.is_dir(&child) {
            chain.push(stem.clone());
            dir = child;
        }
    }
    let mut entry = hub_of(&dir, &src, loader);
    if entry.is_none()
        && loader
            .read(&path)
            .is_some_and(|text| declares_modules(&text))
    {
        // A directory with no entry file whose file declares modules: that file is the entry.
        entry = Some(path.clone());
    }
    Some(Unit {
        name: chain.join("::"),
        place: dir,
        entry,
    })
}

// The search domain: the crate root, and the source tree under it. Directories answer too.
fn domain(path: &Path, loader: &Loader) -> Option<Domain> {
    let path = canonicalize_lenient(path);
    let root = crate_root(&path, loader)?;
    let tree = root.join("src");
    loader.is_dir(&tree).then_some(Domain { root, tree })
}

// Where a unit's children are resolved: its directory, or the dual-track directory beside its file.
fn child_base(unit: &Unit, loader: &Loader) -> PathBuf {
    if loader.is_dir(&unit.place) {
        return unit.place.clone();
    }
    let Some(stem) = unit.place.file_stem() else {
        return unit.place.clone();
    };
    let beside = unit.place.with_file_name(stem);
    if loader.is_dir(&beside) {
        beside
    } else {
        unit.place.clone()
    }
}

// The units a unit declares, with the line and the visibility each is written with.
fn territory(unit: &Unit, loader: &Loader) -> Vec<Decl> {
    let text = unit
        .entry
        .as_ref()
        .and_then(|entry| loader.read(entry))
        .unwrap_or_default();
    let base = child_base(unit, loader);
    let mut out = Vec::new();
    let mut declared = false;
    for (line, (name, vis)) in declarations(&text) {
        declared = true;
        let Some((path, dir)) = resolve_child(&base, &name, loader) else {
            continue;
        };
        out.push(Decl {
            unit: Unit {
                name: name.clone(),
                place: if dir { base.join(&name) } else { path.clone() },
                entry: Some(path),
            },
            line: Some(line),
            from: unit.entry.clone(),
            tags: vec![vis],
        });
    }
    if declared {
        return out;
    }
    // No declarations: the directory's own files are the units, the entry excluded.
    for child in loader.entries(&base).iter() {
        if child.dir {
            continue;
        }
        let Some(stem) = child.name.strip_suffix(".rs") else {
            continue;
        };
        if stem == "mod" || Some(&child.path) == unit.entry.as_ref() {
            continue;
        }
        out.push(Decl {
            unit: Unit {
                name: stem.to_string(),
                place: child.path.clone(),
                entry: Some(child.path.clone()),
            },
            line: None,
            from: None,
            tags: vec!["?".to_string()],
        });
    }
    out
}

// What a file exposes: its `pub` items, then its `pub use`s, nothing dropped.
fn interface(path: &Path, loader: &Loader) -> Vec<String> {
    let text = loader.read(path).unwrap_or_default();
    let mut out = export_items(path, &text);
    for item in re_exports(&text) {
        if !out.contains(&item) {
            out.push(item);
        }
    }
    out
}

// One file's `use` statements, each resolved to the files it lands on.
fn edges(path: &Path, loader: &Loader) -> Vec<RawEdge> {
    let text = loader.read(path).unwrap_or_default();
    let Some(root) = crate_root(path, loader) else {
        return Vec::new();
    };
    let src = root.join("src");
    let Some(chain) = chain_of(path, &src) else {
        return Vec::new();
    };
    let Some(dir) = path.parent() else {
        return Vec::new();
    };
    // The forwarding table is only needed for a path that does not land directly.
    let mut table: Option<Vec<Forward>> = None;
    let mut out = Vec::new();
    for (line, paths, public) in uses(&text) {
        for raw in paths {
            let wrote = raw.join("::");
            let Some(full) = written(&raw, &chain, dir, loader) else {
                // A bare name with nothing beside it points outside the tree; keep it visible.
                out.push(RawEdge {
                    line: line - 1,
                    wrote,
                    symbols: raw.last().cloned().into_iter().collect(),
                    targets: Vec::new(),
                    via: Vec::new(),
                    re_export: public,
                });
                continue;
            };
            let (resolved, via) = if prefix_of(&full, &src, loader).is_some() {
                (full.clone(), Vec::new())
            } else {
                let table = table.get_or_insert_with(|| forwards(path, &src, loader));
                trace(&full, table)
            };
            let mut targets = Vec::new();
            let mut k = resolved.len();
            while k > 0 {
                if let Some(files) = module_files(&resolved[..k], &src, loader) {
                    targets = files;
                    break;
                }
                k -= 1;
            }
            out.push(RawEdge {
                line: line - 1,
                wrote,
                symbols: resolved.last().cloned().into_iter().collect(),
                targets,
                via,
                re_export: public,
            });
        }
    }
    out
}

// The directories a path is made of, as module names.
fn parts_of(path: &Path) -> Vec<String> {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect()
}

fn crate_root(path: &Path, loader: &Loader) -> Option<PathBuf> {
    path.ancestors()
        .find(|dir| loader.is_file(&dir.join("Cargo.toml")))
        .map(Path::to_path_buf)
}

// A file's module chain from the crate root.
fn chain_of(file: &Path, src: &Path) -> Option<Vec<String>> {
    let rel = file.strip_prefix(src).ok()?;
    let stem = rel.file_stem()?.to_string_lossy().into_owned();
    let mut chain = rel.parent().map(parts_of).unwrap_or_default();
    if stem != "mod" && !(chain.is_empty() && (stem == "lib" || stem == "main")) {
        chain.push(stem);
    }
    Some(chain)
}

// The entry file of a module directory: `mod.rs`, the dual-track `x.rs`, or the crate root's.
fn hub_of(dir: &Path, src: &Path, loader: &Loader) -> Option<PathBuf> {
    if dir == src {
        let lib = src.join("lib.rs");
        if loader.is_file(&lib) {
            return Some(lib);
        }
        let main = src.join("main.rs");
        return loader.is_file(&main).then_some(main);
    }
    let module = dir.join("mod.rs");
    if loader.is_file(&module) {
        return Some(module);
    }
    let sibling = dir.with_extension("rs");
    loader.is_file(&sibling).then_some(sibling)
}

fn resolve_child(dir: &Path, name: &str, loader: &Loader) -> Option<(PathBuf, bool)> {
    let place = dir.join(name);
    let module = place.join("mod.rs");
    if loader.is_file(&module) {
        return Some((module, true));
    }
    let file = dir.join(format!("{name}.rs"));
    if !loader.is_file(&file) {
        return None;
    }
    // A dual-track hub: `x.rs` beside an `x/` directory owns that directory, as `unit_of` reads it.
    Some((file, loader.is_dir(&place)))
}

// One text's code view: comments and literals blanked, one line each, the same view the sorter reads.
fn code_of(text: &str) -> outline::Code {
    outline::strip(text, outline::token)
}

// Does this text declare a module that lives in its own file? An inline `mod x { … }` and a `#[cfg]`-hidden declaration both stay out: the first has no file, the second no answer.
pub(super) fn declares_modules(text: &str) -> bool {
    let code = code_of(text);
    let (lines, _) = code.lines();
    lines.into_iter().any(|line| {
        let line = strip_vis(strip_attrs(line.trim_start()));
        line.strip_prefix("mod ").is_some_and(|rest| {
            let rest = rest.trim_end();
            rest.ends_with(';') && !rest.contains('{')
        })
    })
}

// `pub mod x;` lines: the 0-based line, the name, and the visibility as written.
fn declarations(text: &str) -> Vec<(usize, (String, String))> {
    let mut out = Vec::new();
    let code = code_of(text);
    let (lines, _) = code.lines();
    for (at, line) in lines.enumerate() {
        let raw = strip_attrs(line.trim_start());
        let vis = if raw.starts_with("pub") {
            let rest = strip_vis(raw);
            if rest.len() < raw.len() {
                let end = raw
                    .find(')')
                    .map_or_else(|| raw.find(' ').unwrap_or(raw.len()), |i| i + 1);
                raw[..end].trim().to_string()
            } else {
                "pub".to_string()
            }
        } else {
            "private".to_string()
        };
        let rest = strip_vis(raw);
        let Some(rest) = rest.strip_prefix("mod ") else {
            continue;
        };
        let rest = rest.trim_end();
        if !rest.ends_with(';') || rest.contains('{') {
            continue;
        }
        let name = rest.trim_end_matches(';').trim();
        if name.is_empty() || name.contains(' ') {
            continue;
        }
        out.push((at, (name.to_string(), vis)));
    }
    out
}

// A file's `pub` items, signature only: no bodies, no private items.
fn export_items(path: &Path, text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    let table = lang::table(path, text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let raw = strip_attrs(lines[i].trim_start());
        if !raw.starts_with("pub") || !exportable(&table, i) {
            i += 1;
            continue;
        }
        let mut buf = raw.to_string();
        let mut j = i;
        while !buf.contains('{') && !buf.contains(';') && j + 1 < lines.len() && j - i < 6 {
            j += 1;
            buf.push(' ');
            buf.push_str(lines[j].trim());
        }
        let cut = buf.find(['{', ';']).unwrap_or(buf.len());
        let signature = buf[..cut]
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace("( ", "(")
            .replace(" )", ")")
            .replace(",)", ")");
        out.push(signature);
        i = j + 1;
    }
    out
}

fn exportable(table: &Table, at: usize) -> bool {
    table.line(at).is_some_and(|line| {
        line.head()
            && !matches!(
                lang::shape(table, line),
                None | Some("use" | "impl" | "mod")
            )
    })
}

// The `pub use` statements, each on one line.
fn re_exports(text: &str) -> Vec<String> {
    let code = code_of(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < code.len() {
        let raw = strip_attrs(code.at(i).trim_start());
        if !raw.starts_with("pub") || !strip_vis(raw).starts_with("use ") {
            i += 1;
            continue;
        }
        let mut buf = raw.to_string();
        while !buf.contains(';') && i + 1 < code.len() {
            i += 1;
            buf.push_str(code.at(i).trim());
        }
        out.push(buf.split(';').next().unwrap_or("").trim().to_string());
        i += 1;
    }
    out
}

// Every `use` statement: its 1-based start line, the paths it names, and whether it forwards.
fn uses(text: &str) -> Vec<(usize, Vec<Vec<String>>, bool)> {
    let code = code_of(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < code.len() {
        let raw = strip_attrs(code.at(i).trim_start());
        let public = raw.starts_with("pub");
        let stripped = strip_vis(raw);
        let Some(rest) = stripped.strip_prefix("use ") else {
            i += 1;
            continue;
        };
        let start = i;
        let mut buf = rest.trim().to_string();
        while !buf.contains(';') && i + 1 < code.len() {
            i += 1;
            buf.push(' ');
            buf.push_str(code.at(i).trim());
        }
        let body = buf.split(';').next().unwrap_or("");
        out.push((start + 1, expand(body), public));
        i += 1;
    }
    out
}

fn expand(tree: &str) -> Vec<Vec<String>> {
    expand_named(tree)
        .into_iter()
        .map(|(path, _)| path)
        .collect()
}

fn expand_named(tree: &str) -> Vec<(Vec<String>, String)> {
    let tree = tree.trim();
    if tree.is_empty() {
        return Vec::new();
    }
    let mut out: Vec<(Vec<String>, String)> = Vec::new();
    if let Some((head, inner)) = split_group(tree) {
        for part in split_top(inner) {
            let part = part.trim();
            if part.is_empty() {
                continue;
            }
            if let Some((nested, body)) = split_group(part) {
                let mut prefix = segments(head);
                prefix.extend(segments(nested));
                out.extend(expand_named(&format!("{}::{{{body}}}", prefix.join("::"))));
            } else {
                let mut prefix = segments(head);
                let (tail, name) = split_alias(part);
                prefix.extend(segments(tail));
                if named(&name) {
                    out.push((prefix, name));
                }
            }
        }
    } else {
        let (tail, name) = split_alias(tree);
        if named(&name) {
            out.push((segments(tail), name));
        }
    }
    out
}

fn named(name: &str) -> bool {
    !name.is_empty() && name != "*"
}

fn split_alias(text: &str) -> (&str, String) {
    let text = text.trim();
    if let Some((left, right)) = text.split_once(" as ") {
        (left.trim(), right.trim().to_string())
    } else {
        let name = text
            .rsplit("::")
            .find(|part| !part.is_empty())
            .unwrap_or("");
        (text, name.to_string())
    }
}

fn segments(text: &str) -> Vec<String> {
    let name = text.split(" as ").next().unwrap_or(text).trim();
    name.split("::")
        .filter(|part| !part.is_empty())
        .map(str::to_string)
        .collect()
}

fn split_group(tree: &str) -> Option<(&str, &str)> {
    let open = tree.find('{')?;
    let mut depth = 0;
    let mut close = None;
    for (at, ch) in tree.char_indices().skip(open) {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(at);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    let head = tree[..open].trim_end_matches("::").trim();
    Some((head, &tree[open + 1..close]))
}

fn split_top(inner: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0;
    let mut start = 0;
    for (at, ch) in inner.char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(&inner[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    out.push(&inner[start..]);
    out
}

// One forwarded name: where a consumer writes it, where it really lives, and who forwards it.
struct Forward {
    at: Vec<String>,
    to: Vec<String>,
    from: PathBuf,
}

// Every `pub use` on the way from this file up to the crate root.
fn forwards(path: &Path, src: &Path, loader: &Loader) -> Vec<Forward> {
    let mut out = Vec::new();
    let mut place = path.parent().map(Path::to_path_buf);
    while let Some(dir) = place {
        if !dir.starts_with(src) {
            break;
        }
        if let Some(hub) = hub_of(&dir, src, loader)
            && let Some(chain) = chain_of(&hub, src)
            && let Some(text) = loader.read(&hub)
        {
            for (path, name) in pub_uses(&text) {
                let Some(to) = written(&path, &chain, &dir, loader) else {
                    continue;
                };
                let mut at = chain.clone();
                at.push(name);
                out.push(Forward {
                    at,
                    to,
                    from: hub.clone(),
                });
            }
        }
        if dir == src {
            break;
        }
        place = dir.parent().map(Path::to_path_buf);
    }
    out
}

fn pub_uses(text: &str) -> Vec<(Vec<String>, String)> {
    let code = code_of(text);
    let mut out = Vec::new();
    let mut i = 0;
    while i < code.len() {
        let raw = strip_attrs(code.at(i).trim_start());
        if !raw.starts_with("pub") || !strip_vis(raw).starts_with("use ") {
            i += 1;
            continue;
        }
        let mut buf = strip_vis(raw).trim_start().to_string();
        while !buf.contains(';') && i + 1 < code.len() {
            i += 1;
            buf.push(' ');
            buf.push_str(code.at(i).trim());
        }
        out.extend(expand_named(buf.split(';').next().unwrap_or("")));
        i += 1;
    }
    out
}

// A consumer's path as it really points, through any forwarding on the way.
fn trace(path: &[String], forwards: &[Forward]) -> (Vec<String>, Vec<PathBuf>) {
    let mut current = path.to_vec();
    let mut via = Vec::new();
    for _ in 0..8 {
        let mut found: Option<&Forward> = None;
        for forward in forwards {
            if current.len() < forward.at.len() || current[..forward.at.len()] != forward.at[..] {
                continue;
            }
            if found.is_none_or(|old| old.at.len() < forward.at.len()) {
                found = Some(forward);
            }
        }
        let Some(forward) = found else {
            break;
        };
        let mut next = forward.to.clone();
        next.extend(current[forward.at.len()..].iter().cloned());
        if next == current {
            break;
        }
        current = next;
        via.push(forward.from.clone());
    }
    (current, via)
}

// A use path as written inside `dir`: `crate`/`self`/`super`, or a module sitting beside it.
fn written(path: &[String], chain: &[String], dir: &Path, loader: &Loader) -> Option<Vec<String>> {
    if let Some(absolute) = absolute(path, chain) {
        return Some(absolute);
    }
    let first = path.first()?;
    let beside =
        loader.is_file(&dir.join(format!("{first}.rs"))) || loader.is_dir(&dir.join(first));
    beside.then(|| {
        let mut base = chain.to_vec();
        base.extend(path.iter().cloned());
        base
    })
}

// A use path → the path from the crate root, when it names one.
fn absolute(path: &[String], chain: &[String]) -> Option<Vec<String>> {
    let (mut base, rest) = match path.first().map(String::as_str)? {
        "crate" => (Vec::new(), &path[1..]),
        "self" => (chain.to_vec(), &path[1..]),
        "super" => {
            let mut up = 0;
            while path.get(up).map(String::as_str) == Some("super") {
                up += 1;
            }
            if up > chain.len() {
                return None;
            }
            (chain[..chain.len() - up].to_vec(), &path[up..])
        }
        _ => return None,
    };
    base.extend(rest.iter().filter(|part| part.as_str() != "self").cloned());
    Some(base)
}

// The longest prefix of a path that names a module on disk.
fn prefix_of(path: &[String], src: &Path, loader: &Loader) -> Option<Vec<String>> {
    let mut k = path.len();
    while k > 0 {
        if module_files(&path[..k], src, loader).is_some() {
            return Some(path[..k].to_vec());
        }
        k -= 1;
    }
    None
}

// The files a module path may land on, in the order a read tries them.
fn module_files(segs: &[String], src: &Path, loader: &Loader) -> Option<Vec<PathBuf>> {
    let base = segs
        .iter()
        .fold(src.to_path_buf(), |dir, part| dir.join(part));
    let mut out = Vec::new();
    let file = base.with_extension("rs");
    if loader.is_file(&file) {
        out.push(file);
    }
    let module = base.join("mod.rs");
    if loader.is_file(&module) {
        out.push(module);
    }
    (!out.is_empty()).then_some(out)
}

// The `pub` prefix of an item, dropped: `pub(crate) mod x` → `mod x`.
pub(super) fn strip_vis(line: &str) -> &str {
    let line = line.trim_start();
    let Some(rest) = line.strip_prefix("pub") else {
        return line;
    };
    let rest = rest.trim_start();
    if let Some(inner) = rest.strip_prefix('(')
        && let Some(end) = inner.find(')')
    {
        return inner[end + 1..].trim_start();
    }
    rest
}

// The consecutive `#[…]` hats before an item, dropped.
pub(super) fn strip_attrs(mut line: &str) -> &str {
    loop {
        let line_trimmed = line.trim_start();
        if !line_trimmed.starts_with("#[") && !line_trimmed.starts_with("#![") {
            return line_trimmed;
        }
        match attrs_end(line_trimmed) {
            Some(end) => line = &line_trimmed[end..],
            None => return line_trimmed,
        }
    }
}

// The index just past one attribute; brackets are counted, so a nested `[` never ends it early.
fn attrs_end(line: &str) -> Option<usize> {
    let mut depth = 0i32;
    for (at, ch) in line.char_indices() {
        match ch {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some(at + 1);
                }
            }
            _ => {}
        }
    }
    None
}

// Past this many importers, `up` folds them by directory.
const GROUP_AT: usize = 200;

pub(crate) fn view(around: &Around, loader: &Loader, batch: &BTreeSet<PathBuf>) -> Vec<Row> {
    let base = around.base.as_path();
    let title = if around.unit.name.is_empty() {
        "crate".to_string()
    } else {
        around.unit.name.clone()
    };
    let tag = if around.unit.entry.as_deref() == Some(around.file.as_path()) {
        "entry file"
    } else {
        "primer"
    };
    let mut rows: Vec<Row> = vec![row(format!(
        "--- module {title} ({}/) · {tag} ---",
        view::rel(base, &around.unit.place)
    ))];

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

    if outgoing.is_empty() {
        rows.push(row("out (0): none".to_string()));
    } else {
        rows.push(row(view::heading("out", outgoing.len())));
        for edge in outgoing {
            rows.push(row(out_line(base, edge)));
        }
    }

    let mut up: Vec<String> = Vec::new();
    if let Some(decl) = &around.declared_by {
        up.push(decl_line(base, decl, loader));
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

    rows.push(row(scan_line(around, loader)));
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

fn child_line(
    around: &Around,
    child: &Child,
    batch: &BTreeSet<PathBuf>,
    loader: &Loader,
) -> String {
    let label = match child.unit.place.strip_prefix(&around.unit.place) {
        Ok(rest) => {
            let first = rest.components().next().map_or_else(
                || child.unit.name.clone(),
                |c| c.as_os_str().to_string_lossy().into_owned(),
            );
            if loader.is_dir(&child.unit.place) {
                format!("{first}/")
            } else {
                first
            }
        }
        Err(_) => format!("{}.rs", child.unit.name),
    };
    let size = match child.size {
        Size::Files(n) => view::plural(n, "file"),
        Size::Lines(n) => format!("{n}L"),
        Size::Unknown => "?".to_string(),
    };
    let mut line = format!(
        "  {label} {size} {} {} exports ({}): {}",
        child.tags.join(" "),
        if child.has_children { "hub" } else { "leaf" },
        child.interface.len(),
        view::joined_all(&child.interface),
    );
    let entry = child
        .unit
        .entry
        .as_deref()
        .unwrap_or(child.unit.place.as_path());
    if batch.contains(entry) {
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
    // Deps are named from the child's own directory, not the one being viewed.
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
            name = name.strip_suffix(".rs").map(str::to_string).unwrap_or(name);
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

fn decl_line(
    base: &Path,
    decl: &crate::server::agent::tools::fs::lang::graph::Decl,
    loader: &Loader,
) -> String {
    let from = decl.from.as_deref().unwrap_or(decl.unit.place.as_path());
    let raw = decl
        .line
        .and_then(|line| {
            loader.read(from).and_then(|text| {
                text.lines()
                    .nth(line)
                    .map(|line| strip_attrs(line.trim_start()).trim().to_string())
            })
        })
        .unwrap_or_else(|| "declares".to_string());
    format!(
        "{}:{} declares {}",
        view::rel(base, from),
        decl.line.map_or(0, |line| line + 1),
        raw
    )
}

fn out_line(base: &Path, edge: &Edge) -> String {
    let mut line = format!(
        "  {}:{} imports {}",
        view::rel(base, &edge.at),
        edge.line + 1,
        edge.symbols.join(", ")
    );
    if edge.to.is_none() {
        line = format!(
            "  {}:{} imports {} (external)",
            view::rel(base, &edge.at),
            edge.line + 1,
            edge.wrote
        );
    }
    line
}

fn up_line(base: &Path, edge: &Edge) -> String {
    let mut line = format!(
        "{}:{} imports {}",
        view::rel(base, &edge.at),
        edge.line + 1,
        edge.symbols.join(", ")
    );
    if let Some(via) = edge.via.first() {
        let _ = write!(line, " via {}", view::rel(base, via));
    }
    line
}

fn scan_line(around: &Around, loader: &Loader) -> String {
    let boundary = &around.boundary;
    let up = if boundary.no_above {
        "none (this is the crate root)".to_string()
    } else if boundary.complete {
        "crate root (complete)".to_string()
    } else {
        match &boundary.stop {
            Some(dir) => format!("{} (budget)", view::rel(&around.base, dir)),
            None => "stopped".to_string(),
        }
    };
    let declared = around
        .unit
        .entry
        .as_ref()
        .and_then(|entry| loader.read(entry))
        .is_some_and(|text| declares_modules(&text));
    let down = if around.children.is_empty() {
        "nothing deeper"
    } else if declared {
        "declared here"
    } else {
        "by file name"
    };
    format!(
        "[scan: up→{up} | down→{down} | {}, {} files]",
        view::plural(boundary.levels, "level"),
        boundary.files
    )
}
