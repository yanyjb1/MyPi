// The walk: the roots a call stands in, the entries a call names resolved to a directory and an optional pattern, and the matching lines.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Result, anyhow};

use crate::server::agent::tools::fs::item::{self, HitItem};
use crate::server::agent::tools::fs::lang::graph::Loader;
use crate::server::agent::tools::fs::lang::{self, Table};
use crate::server::agent::tools::workspace::canonicalize_lenient;

// Whether a sorter claims this file: `grep` reads what the languages read.
fn readable(path: &Path) -> bool {
    lang::owner(path).is_some()
}

// Minimum files per scan before spawning helper threads, capped at available cores and 8 workers.
const PARALLEL_THRESHOLD: usize = 24;
const MAX_THREADS: usize = 8;

// Where the root of each source tree stands: the session's own directory, and the one under the temp dir a call names.
pub(crate) struct Zone {
    pub(crate) roots: Vec<PathBuf>,
}

// One entry split where its first pattern segment begins: the literal path before it, and the pattern segments after.
fn split(entry: &str) -> (String, Option<Vec<String>>) {
    let parts: Vec<&str> = entry.split(std::path::is_separator).collect();
    let first = parts
        .iter()
        .position(|part| part.chars().any(|c| matches!(c, '*' | '?' | '[')));
    let Some(first) = first else {
        return (entry.to_string(), None);
    };
    let prefix = parts[..first].join(std::path::MAIN_SEPARATOR_STR);
    let pattern = parts[first..]
        .iter()
        .filter(|part| !part.is_empty())
        .map(|part| part.to_string())
        .collect();
    (prefix, Some(pattern))
}

// One resolved `scope` entry: the path it names, and the pattern its remaining segments spell.
pub(crate) struct Picked {
    pub(crate) raw: String,
    pub(crate) base: PathBuf,
    pub(crate) glob: Option<Vec<String>>,
    pub(crate) file: bool,
}

// A call's scope, resolved once for the walk and the answer to share.
pub(crate) struct Scope {
    pub(crate) named: bool,
    pub(crate) picked: Vec<Picked>,
    pub(crate) misses: Vec<String>,
}

// The roots a call looks in: the session's directory always, and one temp-dir root per top-level directory under the temp dir that the call names.
pub(crate) fn zone(cwd: &Path, scope: &[String], loader: &Loader) -> Zone {
    let cwd = canonicalize_lenient(cwd);
    let mut roots: Vec<PathBuf> = vec![cwd.clone()];
    let temp = lang::temp();
    for entry in scope {
        let (prefix, _) = split(entry.trim());
        if prefix.is_empty() {
            continue;
        }
        let named = Path::new(&prefix);
        let joined = if named.is_absolute() {
            named.to_path_buf()
        } else {
            cwd.join(named)
        };
        let real = canonicalize_lenient(&joined);
        let Ok(rest) = real.strip_prefix(&temp) else {
            continue;
        };
        let Some(first) = rest.components().next() else {
            continue;
        };
        let root = temp.join(first);
        if loader.is_dir(&root) && !roots.contains(&root) {
            roots.push(root);
        }
    }
    Zone { roots }
}

// The root a path belongs to, for every path the tools show: the outermost root holding it.
pub(crate) fn base<'a>(zone: &'a Zone, path: &Path) -> &'a Path {
    zone.roots
        .iter()
        .filter(|root| path.starts_with(root))
        .min_by_key(|root| root.components().count())
        .map_or(zone.roots[0].as_path(), std::path::PathBuf::as_path)
}

// Every entry a call named, resolved to the path it stands in, and one line per entry that could not be used.
pub(crate) fn roots(zone: &Zone, scope: &mut Vec<String>, loader: &Loader) -> Scope {
    let named = !scope.is_empty();
    if !named {
        let picked = zone
            .roots
            .iter()
            .map(|root| Picked {
                raw: String::new(),
                base: root.clone(),
                glob: None,
                file: false,
            })
            .collect();
        return Scope {
            named,
            picked,
            misses: Vec::new(),
        };
    }
    let mut picked: Vec<Picked> = Vec::new();
    let mut misses: Vec<String> = Vec::new();

    // One entry per path, however many times the call named it.
    let mut held: Vec<String> = Vec::new();
    scope.retain(|entry| {
        let repeated = held.contains(entry);
        held.push(entry.clone());
        !repeated
    });

    for entry in scope {
        let raw = entry.trim();
        if raw.is_empty() {
            misses.push("[scope] (empty): no path".to_string());
            continue;
        }
        let (prefix, glob) = split(raw);
        let base = if prefix.is_empty() {
            zone.roots[0].clone()
        } else {
            let named = Path::new(&prefix);
            let joined = if named.is_absolute() {
                named.to_path_buf()
            } else {
                zone.roots[0].join(named)
            };
            canonicalize_lenient(&joined)
        };
        if !loader.is_dir(&base) && crate::server::agent::tools::secrets::hidden(&base) {
            misses.push(format!("[scope] {raw}: a protected file"));
        } else if !loader.is_file(&base) && !loader.is_dir(&base) {
            misses.push(format!("[scope] {raw}: does not exist"));
        } else if !zone
            .roots
            .iter()
            .any(|root| lang::within(root, &base, loader))
        {
            misses.push(format!(
                "[scope] {raw}: outside the source tree (use `read` instead)"
            ));
        } else if loader.is_dir(&base) {
            picked.push(Picked {
                raw: raw.to_string(),
                base,
                glob,
                file: false,
            });
        } else if glob.is_some() {
            misses.push(format!("[scope] {raw}: names a file, not a directory"));
        } else if readable(&base) {
            picked.push(Picked {
                raw: raw.to_string(),
                base,
                glob: None,
                file: true,
            });
        } else {
            misses.push(format!(
                "[scope] {raw}: unindexed file type for `grep` (use `read` instead)"
            ));
        }
    }
    Scope {
        named,
        picked,
        misses,
    }
}

// What the call looks for.
pub(crate) enum Matcher {
    Text(String),
    Pattern(regex::Regex),
}

impl Matcher {
    pub(crate) fn text(query: &str) -> Self {
        Self::Text(query.to_string())
    }

    // A pattern as written; its own syntax errors are the model's to fix.
    pub(crate) fn pattern(query: &str) -> Result<Self> {
        regex::Regex::new(query).map(Self::Pattern).map_err(|e| {
            anyhow!("`query` is not a valid pattern: {e}; leave `regex` off to search it as text")
        })
    }

    fn hits(&self, line: &str) -> bool {
        match self {
            Self::Text(needle) => line.contains(needle.as_str()),
            Self::Pattern(pattern) => pattern.is_match(line),
        }
    }
}

// One file the walk reads, the items its hits make, and its pieces.
pub(crate) struct File {
    pub(crate) path: PathBuf,
    pub(crate) text: Arc<String>,
    pub(crate) items: Vec<HitItem>,
    pub(crate) table: Arc<Table>,
}

// Every file these entries name, read in parallel. A single unglobbed directory reuses the loader's cached `Arc<[PathBuf]>` directly without cloning into a `Vec`.
pub(crate) fn collect(picked: &[Picked], matcher: &Matcher, loader: &Loader) -> Vec<File> {
    if let [one] = picked
        && !one.file
        && one.glob.is_none()
    {
        if loader.stopped() {
            return Vec::new();
        }
        let paths = loader.files(&one.base);
        return scan_paths(&paths, matcher, loader);
    }

    let mut named: BTreeSet<PathBuf> = BTreeSet::new();
    for one in picked {
        if loader.stopped() {
            break;
        }
        if one.file {
            named.insert(one.base.clone());
            continue;
        }
        let glob = one.glob.as_deref();
        for file in loader.files(&one.base).iter() {
            if glob.is_none_or(|pattern| under(&one.base, file, pattern)) {
                named.insert(file.clone());
            }
        }
    }
    let paths: Vec<PathBuf> = named.into_iter().collect();
    scan_paths(&paths, matcher, loader)
}

fn scan_paths(paths: &[PathBuf], matcher: &Matcher, loader: &Loader) -> Vec<File> {
    if paths.len() < PARALLEL_THRESHOLD {
        return read_all(paths, matcher, loader);
    }
    let workers = std::thread::available_parallelism()
        .map_or(1, |n| n.get())
        .min(MAX_THREADS)
        .min(paths.len().div_ceil(PARALLEL_THRESHOLD));
    if workers <= 1 {
        return read_all(paths, matcher, loader);
    }
    let batch = paths.len().div_ceil(workers);
    let mut out: Vec<File> = Vec::with_capacity(paths.len());
    std::thread::scope(|scope| {
        let handles: Vec<_> = paths
            .chunks(batch)
            .map(|chunk| scope.spawn(move || read_all(chunk, matcher, loader)))
            .collect();
        for handle in handles {
            out.extend(handle.join().unwrap_or_default());
        }
    });
    out
}

fn under(base: &Path, file: &Path, pattern: &[String]) -> bool {
    let Ok(rest) = file.strip_prefix(base) else {
        return false;
    };
    let rest = rest.to_string_lossy();
    let steps: Vec<&str> = rest
        .split(std::path::is_separator)
        .filter(|step| !step.is_empty())
        .collect();
    path_matches(pattern, &steps)
}

fn path_matches(pattern: &[String], steps: &[&str]) -> bool {
    match pattern.first() {
        None => steps.is_empty(),
        Some(one) if one == "**" => {
            (0..=steps.len()).any(|skip| path_matches(&pattern[1..], &steps[skip..]))
        }
        Some(one) => match steps.split_first() {
            Some((head, rest)) if segment(one, head) => path_matches(&pattern[1..], rest),
            _ => false,
        },
    }
}

// Whether one name matches one pattern segment: `*` any run, `?` one character, `[...]` one of a set. ASCII paths run zero-allocation on byte slices.
fn segment(pattern: &str, name: &str) -> bool {
    if pattern.is_ascii() && name.is_ascii() {
        return segment_bytes(pattern.as_bytes(), name.as_bytes());
    }
    let pattern: Vec<char> = pattern.chars().collect();
    let name: Vec<char> = name.chars().collect();
    segment_chars(&pattern, &name)
}

fn segment_bytes(pattern: &[u8], name: &[u8]) -> bool {
    let mut at = 0;
    let mut step = 0;
    let mut star: Option<(usize, usize)> = None;
    while step < name.len() {
        match pattern.get(at) {
            Some(b'*') => {
                star = Some((at, step));
                at += 1;
            }
            Some(b'?') => {
                at += 1;
                step += 1;
            }
            Some(b'[') => {
                let width = class_bytes(&pattern[at..], name[step]);
                match width {
                    Some(width) => {
                        at += width;
                        step += 1;
                    }
                    None => match star {
                        Some((back, from)) => {
                            at = back + 1;
                            step = from + 1;
                            star = Some((back, from + 1));
                        }
                        None => return false,
                    },
                }
            }
            Some(&literal) if literal == name[step] => {
                at += 1;
                step += 1;
            }
            _ => match star {
                Some((back, from)) => {
                    at = back + 1;
                    step = from + 1;
                    star = Some((back, from + 1));
                }
                None => return false,
            },
        }
    }
    while pattern.get(at) == Some(&b'*') {
        at += 1;
    }
    at == pattern.len()
}

fn class_bytes(pattern: &[u8], target: u8) -> Option<usize> {
    let mut at = 1;
    let negated = matches!(pattern.get(at), Some(b'!'));
    if negated {
        at += 1;
    }
    let mut matched = false;
    let mut any = false;
    while let Some(&c) = pattern.get(at) {
        if c == b']' {
            if !any {
                return None;
            }
            return (matched != negated).then_some(at + 1);
        }
        any = true;
        let high = match (pattern.get(at + 1), pattern.get(at + 2)) {
            (Some(b'-'), Some(&end)) if end != b']' => {
                at += 2;
                end
            }
            _ => c,
        };
        if c <= target && target <= high {
            matched = true;
        }
        at += 1;
    }
    None
}

fn segment_chars(pattern: &[char], name: &[char]) -> bool {
    let mut at = 0;
    let mut step = 0;
    // The last `*` stands aside as the one backtrack point, so a greedy run costs no recursion.
    let mut star: Option<(usize, usize)> = None;
    while step < name.len() {
        match pattern.get(at) {
            Some('*') => {
                star = Some((at, step));
                at += 1;
            }
            Some('?') => {
                at += 1;
                step += 1;
            }
            Some('[') => {
                let width = class(&pattern[at..])
                    .filter(|(set, _)| set.contains(name[step]))
                    .map(|(_, width)| width);
                match width {
                    Some(width) => {
                        at += width;
                        step += 1;
                    }
                    None => match star {
                        Some((back, from)) => {
                            at = back + 1;
                            step = from + 1;
                            star = Some((back, from + 1));
                        }
                        None => return false,
                    },
                }
            }
            Some(&literal) if literal == name[step] => {
                at += 1;
                step += 1;
            }
            _ => match star {
                Some((back, from)) => {
                    at = back + 1;
                    step = from + 1;
                    star = Some((back, from + 1));
                }
                None => return false,
            },
        }
    }
    while pattern.get(at) == Some(&'*') {
        at += 1;
    }
    at == pattern.len()
}

// A bracket class: the character ranges it takes, whether it is negated, and how far it runs in the segment.
struct Class {
    ranges: Vec<(char, char)>,
    negated: bool,
}

impl Class {
    fn contains(&self, c: char) -> bool {
        self.ranges
            .iter()
            .any(|(low, high)| *low <= c && c <= *high)
            != self.negated
    }
}

// The class a segment opens with; none when no `]` closes it, and then the `[` is a literal.
fn class(pattern: &[char]) -> Option<(Class, usize)> {
    let mut at = 1;
    let negated = matches!(pattern.get(at), Some('!'));
    if negated {
        at += 1;
    }
    let mut ranges: Vec<(char, char)> = Vec::new();
    while let Some(&c) = pattern.get(at) {
        if c == ']' {
            if ranges.is_empty() {
                return None;
            }
            return Some((Class { ranges, negated }, at + 1));
        }
        let high = match (pattern.get(at + 1), pattern.get(at + 2)) {
            (Some('-'), Some(&end)) if end != ']' => {
                at += 2;
                end
            }
            _ => c,
        };
        ranges.push((c, high));
        at += 1;
    }
    None
}

fn read_all(paths: &[PathBuf], matcher: &Matcher, loader: &Loader) -> Vec<File> {
    paths
        .iter()
        .filter_map(|path| read(path, matcher, loader))
        .collect()
}

// One file's hits and its table; a file that cannot be read is simply not there.
fn read(path: &Path, matcher: &Matcher, loader: &Loader) -> Option<File> {
    let text = loader.read(path)?;
    let hits: Vec<usize> = text
        .lines()
        .enumerate()
        .filter(|(_, line)| matcher.hits(line))
        .map(|(at, _)| at)
        .collect();
    // Regex searches skip cross-file symbol relations, so zero-hit files need no line table parse.
    if hits.is_empty() && matches!(matcher, Matcher::Pattern(_)) {
        return None;
    }
    let table = loader.table(path, &text);
    let items = item::group_hits(&table, &hits);
    Some(File {
        path: path.to_path_buf(),
        text,
        items,
        table,
    })
}
