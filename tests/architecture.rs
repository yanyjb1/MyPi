// Architecture layering guard: verifies downward-only module dependencies across src/.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

// `(module prefix, module prefixes it may reference)`. Anything else a file names is a violation, and a module with no row may reference nothing: placing a new module is a deliberate act, not a default that happens to compile.
const ALLOWED: &[(&str, &[&str])] = &[
    // Leaves: the standard library only.
    ("ansi", &[]),
    ("cli", &[]),
    ("i18n", &[]),
    ("platform", &[]),
    // One git call runs in a process tree of its own.
    ("git", &["platform"]),
    // The browser asks the system for a process and a directory; its configuration arrives as a value from the caller, never by opening the file itself.
    ("browser", &["platform", "server::config"]),
    // The wire: contract, line and stream are vocabulary, transport and endpoint are mechanics, and only the server half names the api.
    ("ipc::contract", &[]),
    ("ipc::endpoint", &[]),
    ("ipc::line", &[]),
    ("ipc::transport", &["ipc::endpoint"]),
    (
        // The stream reclaims idle memory at its blocking write, so it names the platform.
        "ipc::stream",
        &["ipc::contract", "ipc::line", "ipc::transport", "platform"],
    ),
    (
        "ipc::client",
        &[
            "ipc::contract",
            "ipc::endpoint",
            "ipc::line",
            "ipc::transport",
        ],
    ),
    (
        "ipc::server",
        &[
            "ipc::contract",
            "ipc::endpoint",
            "ipc::line",
            "ipc::stream",
            "ipc::transport",
            "server::api",
        ],
    ),
    // ACP protocol layer: shared schema/wire leaves, client bridge (ACP <-> MyPi IPC), and stdio server.
    ("acp::schema", &[]),
    ("acp::wire", &["platform"]),
    (
        "acp::client",
        &[
            "acp::schema",
            "acp::wire",
            "ipc::contract",
            "ipc::endpoint",
            "ipc::line",
            "ipc::stream",
            "ipc::transport",
            "platform",
            "server::config",
        ],
    ),
    (
        "acp::server",
        &[
            "acp::schema",
            "acp::wire",
            "ipc::client",
            "ipc::contract",
            "ipc::endpoint",
            "platform",
        ],
    ),
    // The backend, bottom to top.
    ("server::storage", &["platform"]),
    ("server::config", &["ipc::endpoint", "platform"]),
    ("server::agent::contract", &["ipc::contract"]),
    (
        "server::agent::request",
        &[
            "ipc::contract",
            "platform",
            "server::agent::contract",
            "server::config",
        ],
    ),
    (
        "server::agent::tools",
        &[
            "ansi",
            "browser",
            "git",
            "platform",
            "server::agent::contract",
            "server::config",
        ],
    ),
    (
        "server::agent::loop",
        &[
            "ansi",
            "browser",
            "ipc::contract",
            "platform",
            "server::agent::contract",
            "server::agent::request",
            "server::agent::tools",
            "server::config",
            "server::storage",
        ],
    ),
    (
        "server::api",
        &[
            "ipc::contract",
            "platform",
            "server::agent",
            "server::config",
            "server::storage",
        ],
    ),
    // The front end, bottom to top.
    (
        "ui::session",
        &["ipc::client", "ipc::contract", "ipc::endpoint"],
    ),
    (
        "ui::tui",
        &[
            "ansi",
            "git",
            "i18n",
            "ipc::contract",
            "platform",
            "ui::session",
        ],
    ),
    (
        "ui::bridge",
        &[
            "git",
            "ipc::client",
            "ipc::contract",
            "ipc::endpoint",
            "platform",
            "ui::session",
        ],
    ),
    (
        "ui::orchestra",
        &["ipc::contract", "ipc::endpoint", "platform", "ui::session"],
    ),
    // The built-in benchmark driver wires the local server and headless TUI together.
    (
        "bench",
        &[
            "ipc::contract",
            "ipc::endpoint",
            "platform",
            "server::storage",
            "ui::orchestra",
            "ui::session",
            "ui::tui",
        ],
    ),
];

// Every `.rs` file under `src/`, except sibling `tests.rs` files: a moved-out test half is not production code, and test code is allowed to reach across layers.
fn rust_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let p = entry.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().is_some_and(|e| e == "rs") {
                if p.file_name().is_some_and(|n| n == "tests.rs") {
                    continue;
                }
                out.push(p);
            }
        }
    }
    out.sort();
    out
}

// A file's module path: `src/server/agent/tools.rs` → `server::agent::tools`, `src/server/ai/mod.rs` → `server::ai`.
fn module_path(root: &Path, file: &Path) -> String {
    let rel = file.strip_prefix(root).unwrap_or(file);
    let mut segs: Vec<String> = rel
        .components()
        .map(|c| c.as_os_str().to_string_lossy().to_string())
        .collect();
    if let Some(last) = segs.last_mut() {
        *last = last.trim_end_matches(".rs").to_string();
    }
    if segs.last().is_some_and(|s| s == "mod") {
        segs.pop();
    }
    segs.join("::")
}

// `crate::` reference paths in a source string. Comments are skipped and braced `use` blocks are expanded.
fn refs(src: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let mut cleaned = String::with_capacity(src.len());
    for line in src.lines() {
        if !line.trim_start().starts_with("//") {
            cleaned.push_str(line);
            cleaned.push('\n');
        }
    }
    let mut rest = cleaned.as_str();
    while let Some(pos) = rest.find("crate::") {
        let after = &rest[pos + "crate::".len()..];
        if let Some(group) = after.strip_prefix('{') {
            if let Some(close) = group.find('}') {
                for item in group[..close].split(',') {
                    let compact: String = item.chars().filter(|c| !c.is_whitespace()).collect();
                    if !compact.is_empty() {
                        out.insert(compact);
                    }
                }
                rest = &group[close + 1..];
                continue;
            }
        } else if let Some(chain) = ident_chain(after) {
            out.insert(chain);
        }
        rest = after;
    }
    out
}

fn ident_chain(after: &str) -> Option<String> {
    let mut chain = String::new();
    let mut rest = after;
    loop {
        if let Some(raw) = rest.strip_prefix("r#") {
            rest = raw;
        }
        let ident: String = rest
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if ident.is_empty() {
            return Some(chain).filter(|c| !c.is_empty());
        }
        chain.push_str(&ident);
        match rest.get(ident.len()..) {
            Some(tail) if tail.starts_with("::") => {
                chain.push_str("::");
                rest = &tail[2..];
            }
            _ => return Some(chain),
        }
    }
}

fn under(path: &str, prefix: &str) -> bool {
    path == prefix || path.starts_with(&format!("{prefix}::"))
}

// A file's production half: `#[cfg(test)] mod …` blocks are dropped, because test code legitimately reaches across layers.
fn production_source(text: &str) -> String {
    const MARK: &str = "#[cfg(test)]";
    let mut out = String::new();
    let mut rest = text;
    loop {
        let Some(pos) = rest.find(MARK) else {
            out.push_str(rest);
            return out;
        };
        out.push_str(&rest[..pos]);
        let after = &rest[pos + MARK.len()..];
        if !after.trim_start().starts_with("mod ") {
            rest = after;
            continue;
        }
        let Some(open) = after.find('{') else {
            return out;
        };
        let mut depth = 0usize;
        let mut end = None;
        for (i, c) in after[open..].char_indices() {
            match c {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(open + i + 1);
                        break;
                    }
                }
                _ => {}
            }
        }
        match end {
            Some(e) => rest = &after[e..],
            None => return out,
        }
    }
}

fn allowed(region: &str) -> Vec<&'static str> {
    ALLOWED
        .iter()
        .filter(|(m, _)| under(region, m))
        .flat_map(|(_, a)| a.iter().copied())
        .collect()
}

fn region(module: &str) -> &str {
    let mut parts = module.split("::");
    let first = parts.next().unwrap_or(module);
    match (first, parts.next(), parts.next()) {
        ("server", Some("agent"), Some(third)) => {
            let end = first.len() + 2 + "agent".len() + 2 + third.len();
            module.get(..end).unwrap_or(module)
        }
        ("server" | "ui" | "ipc" | "acp", Some(second), _) => {
            let end = first.len() + 2 + second.len();
            module.get(..end).unwrap_or(module)
        }
        _ => first,
    }
}

fn violations(root: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for file in rust_files(root) {
        let module = module_path(root, &file);
        let here = region(&module);
        if here == "lib" || here == "main" {
            continue;
        }
        let permitted = allowed(here);
        let src = production_source(&std::fs::read_to_string(&file).unwrap());
        for target in refs(&src) {
            if region(&target) == here || permitted.iter().any(|p| under(&target, p)) {
                continue;
            }
            found.push(format!(
                "{}: {module} -> {target}",
                file.strip_prefix(root).unwrap_or(&file).display()
            ));
        }
    }
    found
}

fn src_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

#[test]
fn the_layer_matrix_holds() {
    let root = src_root();
    let found = violations(&root);
    assert!(
        found.is_empty(),
        "分层被打破（只允许向下依赖）：\n  {}",
        found.join("\n  ")
    );
}

#[test]
fn the_walker_reads_a_whole_path() {
    assert_eq!(
        ident_chain("server::api::Api"),
        Some("server::api::Api".into())
    );
    assert_eq!(
        ident_chain("ipc::contract::Frame;"),
        Some("ipc::contract::Frame".into())
    );
    assert_eq!(ident_chain("ansi"), Some("ansi".into()));
    assert_eq!(ident_chain("::x"), None);
    let multiline =
        "use crate::{\n    server::api::Api,\n    // ui::tui::App,\n    platform::log,\n};\n";
    let found = refs(multiline);
    assert!(found.contains("server::api::Api"), "{found:?}");
    assert!(found.contains("platform::log"), "{found:?}");
    assert!(!found.contains("ui::tui::App"), "{found:?}");
}

#[test]
fn the_server_never_learns_about_the_terminal() {
    let root = src_root();
    let found: Vec<String> = violations(&root)
        .into_iter()
        .filter(|v| v.starts_with("server/"))
        .collect();
    assert!(
        found.is_empty(),
        "server 不得依赖 tui（Telegram 桥接会作为第二个订阅端接入）：\n  {}",
        found.join("\n  ")
    );
}

#[test]
fn the_stripper_ignores_test_modules_only() {
    let text = "use crate::server::storage::Store;\n#[cfg(test)]\nmod tests {\n    use crate::tui::app::App;\n}\npub fn f() { let _ = crate::server::x(); }\n";
    let prod = production_source(text);
    assert!(prod.contains("crate::server::storage"), "{prod}");
    assert!(prod.contains("crate::server"), "生产代码不能被吞掉: {prod}");
    assert!(!prod.contains("crate::tui"), "测试模块必须被剔除: {prod}");
    let text = "#[cfg(test)]\npub fn for_tests() {}\npub fn real() { let _ = crate::server::entry::x(); }\n";
    let prod = production_source(text);
    assert!(prod.contains("crate::server::entry"), "{prod}");
}
