// Completion candidates: which level the cursor is on, and what that level offers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use crate::ui::tui::lang::Lang;
use crate::ui::tui::text::display_width;
use crate::ui::tui::zone::main::desk::Reply;
use crate::ui::tui::zone::main::input::command::{self, Arg, path_shaped, word, word_index};
use crate::ui::tui::zone::main::reserved::hand::{step_clamp, window_start};
use crate::ui::tui::zone::main::reserved::pools::{Candidate, Pools};

pub const MAX_VISIBLE: usize = 8;
const MAX_ENTRIES: usize = 2000;
const MAX_CACHED_DIRS: usize = 16;
const DIR_TTL: Duration = Duration::from_secs(2);
const SCAN_DEBOUNCE: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CandidateKind {
    Command,
    Plain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Completion {
    pub kind: CandidateKind,
    pub name: String,
    pub hits: Vec<usize>,
    pub detail: String,
    pub is_dir: bool,
    pub insert: String,
}

pub struct Look<'a> {
    pub cwd: &'a Path,
    pub home: &'a Path,
    pub pools: Option<&'a Pools>,
    pub efforts: &'a [String],
    pub lang: Lang,
}

#[derive(Default)]
pub struct Scan {
    dirs: HashMap<PathBuf, (Instant, Option<SystemTime>, Vec<Entry>)>,
    dirty: Option<(PathBuf, Instant)>,
    cmd_details: HashMap<(&'static str, &'static str), String>,
}

struct Entry {
    name: String,
    lower: String,
    is_dir: bool,
}

impl Scan {
    // Non-blocking lookup on keystrokes: serve cached entries immediately and schedule a one-shot debounced scan if stale or missing.
    fn entries(&mut self, dir: &Path) -> &[Entry] {
        let now = Instant::now();
        let needs_refresh = match self.dirs.get(dir) {
            Some((checked_at, _, _)) => now.saturating_duration_since(*checked_at) >= DIR_TTL,
            None => true,
        };
        if needs_refresh {
            self.dirty = Some((dir.to_path_buf(), now + SCAN_DEBOUNCE));
        }
        self.dirs
            .get(dir)
            .map_or(&[], |(_, _, list)| list.as_slice())
    }

    pub fn has_pending(&self) -> bool {
        self.dirty.is_some()
    }

    pub fn next_wakeup(&self) -> Option<Duration> {
        let (_, due) = self.dirty.as_ref()?;
        Some(due.saturating_duration_since(Instant::now()))
    }

    pub fn poll_due(&mut self) -> bool {
        let Some((_, due)) = self.dirty.as_ref() else {
            return false;
        };
        if Instant::now() < *due {
            return false;
        }
        self.flush_now()
    }

    pub fn flush_now(&mut self) -> bool {
        let Some((dir, _)) = self.dirty.take() else {
            return false;
        };
        let now = Instant::now();
        let modified = std::fs::metadata(&dir).and_then(|m| m.modified()).ok();
        let unchanged = modified.is_some()
            && self
                .dirs
                .get(&dir)
                .is_some_and(|(_, cached, _)| *cached == modified);
        if unchanged {
            if let Some((checked_at, _, _)) = self.dirs.get_mut(&dir) {
                *checked_at = now;
            }
            return false;
        }
        if self.dirs.len() >= MAX_CACHED_DIRS && !self.dirs.contains_key(&dir) {
            if let Some(oldest) = self
                .dirs
                .iter()
                .min_by_key(|(_, (checked_at, _, _))| *checked_at)
                .map(|(k, _)| k.clone())
            {
                self.dirs.remove(&oldest);
            }
        }
        self.dirs.insert(dir.clone(), (now, modified, list(&dir)));
        true
    }

    pub fn cancel_pending(&mut self) {
        self.dirty = None;
    }

    fn command_detail(&mut self, lang: Lang, key: &'static str) -> String {
        let code = lang.code();
        self.cmd_details
            .entry((code, key))
            .or_insert_with(|| crate::i18n::render(code, key, &serde_json::Value::Null))
            .clone()
    }
}

fn list(dir: &Path) -> Vec<Entry> {
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<Entry> = read
        .flatten()
        .take(MAX_ENTRIES)
        .map(|e| {
            let name = e.file_name().to_string_lossy().to_string();
            Entry {
                lower: name.to_lowercase(),
                name,
                is_dir: e.file_type().map(|t| t.is_dir()).unwrap_or(false),
            }
        })
        .collect();
    // Directories first, then case-insensitive name; ranks sort stably on top.
    out.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then_with(|| a.lower.cmp(&b.lower)));
    out
}

pub struct Found {
    pub word: String,
    pub from: usize,
    pub items: Vec<Completion>,
    pub total: usize,
    pub names: bool,
}

pub fn suggest(line: &str, cursor: usize, look: &Look, scan: &mut Scan) -> Found {
    let chars: Vec<char> = line.chars().collect();
    let cursor = cursor.min(chars.len());
    if cursor == 0 {
        scan.cancel_pending();
        return Found {
            word: String::new(),
            from: 0,
            items: Vec::new(),
            total: 0,
            names: false,
        };
    }
    let before: String = chars[..cursor].iter().collect();
    let (from, word) = word(line, cursor);
    let (items, names, total) = if chars[0] == '/' && !before.contains('\n') {
        command_line(&before, &word, look, scan)
    } else {
        let (items, total) = path_items(&word, look, scan, false);
        (items, false, total)
    };
    Found {
        word,
        from,
        items,
        total,
        names,
    }
}

fn command_line(
    before: &str,
    word: &str,
    look: &Look,
    scan: &mut Scan,
) -> (Vec<Completion>, bool, usize) {
    if word_index(before) == 0 {
        let total = command::TABLE.iter().map(|m| 1 + m.aliases.len()).sum();
        return (command_items(word, look.lang, scan), false, total);
    }
    let empty: &[Candidate] = &[];
    let pool = |pick: fn(&Pools) -> &[Candidate]| look.pools.map_or(empty, pick);
    match command::slot(before) {
        Some(Some(Arg::Model)) => {
            let names = pool(|p| &p.models);
            (name_items(names, word, false), true, names.len())
        }
        Some(Some(Arg::Profile)) => {
            let names = pool(|p| &p.profiles);
            (name_items(names, word, false), true, names.len())
        }
        Some(Some(Arg::Skill)) => {
            let names = pool(|p| &p.skills);
            (name_items(names, word, true), true, names.len())
        }
        Some(Some(Arg::Path)) => {
            let (items, total) = path_items(word, look, scan, true);
            (items, false, total)
        }
        Some(Some(Arg::Effort)) => (
            effort_items(word, look.efforts),
            false,
            look.efforts.len() + 1,
        ),
        Some(Some(Arg::Number | Arg::Text) | None) | None => (Vec::new(), false, 0),
    }
}

fn finish(mut ranked: Vec<(Rank, Completion)>, by_name: bool) -> Vec<Completion> {
    if by_name {
        ranked.sort_by(|(_, a), (_, b)| a.name.cmp(&b.name));
    }
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, c)| c).collect()
}

fn command_items(word: &str, lang: Lang, scan: &mut Scan) -> Vec<Completion> {
    let mut out = Vec::new();
    for meta in command::TABLE {
        for name in std::iter::once(meta.name).chain(meta.aliases.iter().copied()) {
            let Some((rank, hits)) = matches(word, name, false) else {
                continue;
            };
            let insert = if meta.args.is_empty() {
                name.to_string()
            } else {
                format!("{name} ")
            };
            out.push((
                rank,
                Completion {
                    kind: CandidateKind::Command,
                    name: name.to_string(),
                    hits,
                    detail: scan.command_detail(lang, meta.detail),
                    is_dir: false,
                    insert,
                },
            ));
        }
    }
    finish(out, true)
}

fn effort_items(word: &str, efforts: &[String]) -> Vec<Completion> {
    let out = std::iter::once("auto")
        .chain(efforts.iter().map(String::as_str))
        .filter_map(|name| {
            let (rank, hits) = matches(word, name, false)?;
            Some((
                rank,
                Completion {
                    kind: CandidateKind::Plain,
                    name: name.to_string(),
                    hits,
                    detail: String::new(),
                    is_dir: false,
                    insert: name.to_string(),
                },
            ))
        })
        .collect();
    finish(out, false)
}

fn name_items(names: &[Candidate], word: &str, space: bool) -> Vec<Completion> {
    let out = names
        .iter()
        .filter_map(|item| {
            let (rank, hits) = matches(word, &item.value, false)?;
            Some((
                rank,
                Completion {
                    kind: CandidateKind::Plain,
                    name: item.value.clone(),
                    hits,
                    detail: item.detail.clone(),
                    is_dir: false,
                    insert: if space {
                        format!("{} ", item.value)
                    } else {
                        item.value.clone()
                    },
                },
            ))
        })
        .collect();
    finish(out, true)
}

fn path_items(word: &str, look: &Look, scan: &mut Scan, forced: bool) -> (Vec<Completion>, usize) {
    if !forced && !path_shaped(word) {
        scan.cancel_pending();
        return (Vec::new(), 0);
    }
    let (dir_part, prefix) = match word.rfind('/') {
        Some(i) => (&word[..=i], &word[i + 1..]),
        None => ("", word),
    };
    let real = if dir_part.is_empty() {
        look.cwd.to_path_buf()
    } else {
        let expanded = expand_tilde(dir_part, look.home);
        if expanded.is_absolute() {
            expanded
        } else {
            look.cwd.join(expanded)
        }
    };
    let entries = scan.entries(&real);
    let total = entries.len();
    let out = entries
        .iter()
        .filter_map(|entry| {
            let (rank, hits) = matches(prefix, &entry.name, true)?;
            let suffix = if entry.is_dir { "/" } else { "" };
            Some((
                rank,
                Completion {
                    kind: CandidateKind::Plain,
                    name: format!("{}{suffix}", entry.name),
                    hits,
                    detail: String::new(),
                    is_dir: entry.is_dir,
                    insert: format!("{dir_part}{}{suffix}", entry.name),
                },
            ))
        })
        .collect();
    (finish(out, false), total)
}

pub fn expand_tilde(s: &str, home: &Path) -> PathBuf {
    if s == "~" {
        return home.to_path_buf();
    }
    if let Some(rest) = s
        .strip_prefix('~')
        .and_then(|rest| rest.strip_prefix(['/', '\\']))
    {
        return home.join(rest);
    }
    s.into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Rank {
    Prefix,
    Fuzzy,
}

fn matches(typed: &str, name: &str, dots: bool) -> Option<(Rank, Vec<usize>)> {
    let count = typed.chars().count();
    let typed = typed.to_lowercase();
    let name_lower = name.to_lowercase();
    let bare = if dots {
        typed.strip_prefix('.').unwrap_or(&typed)
    } else {
        &typed
    };
    let mut forms = [name_lower.as_str(), ""];
    let n = if dots && name_lower.starts_with('.') {
        forms[1] = &name_lower[1..];
        2
    } else {
        1
    };
    if forms[..n]
        .iter()
        .any(|f| f.starts_with(&typed) || (dots && f.starts_with(bare)))
    {
        return Some((Rank::Prefix, (0..count).collect()));
    }
    is_subsequence(&typed, &name_lower)
        .or_else(|| is_bag_match(&typed, &name_lower))
        .map(|hits| (Rank::Fuzzy, hits))
}

fn is_subsequence(needle: &str, hay: &str) -> Option<Vec<usize>> {
    let mut hits = Vec::new();
    let mut it = hay.chars().enumerate();
    for n in needle.chars() {
        let (idx, _) = it.find(|&(_, h)| h == n)?;
        hits.push(idx);
    }
    Some(hits)
}

fn is_bag_match(needle: &str, hay: &str) -> Option<Vec<usize>> {
    let mut hay_chars: Vec<char> = hay.chars().collect();
    let mut hits = Vec::new();
    for n in needle.chars() {
        let pos = hay_chars.iter().position(|&h| h == n)?;
        hits.push(pos);
        hay_chars[pos] = '\0';
    }
    hits.sort_unstable();
    Some(hits)
}

pub fn anchor_column(text: &str, cursor: usize, cursor_col: usize) -> usize {
    let before: String = text.chars().take(cursor).collect();
    let (_, word) = word(text, cursor);
    if text.starts_with('/') && !before.contains('\n') {
        return cursor_col.saturating_sub(display_width(&word));
    }
    let segment = word.rfind('/').map_or(word.as_str(), |i| &word[i + 1..]);
    cursor_col.saturating_sub(display_width(segment))
}

pub fn common_prefix(items: &[Completion]) -> Option<String> {
    let mut prefix: Vec<char> = items.first()?.insert.chars().collect();
    for it in &items[1..] {
        let n = prefix
            .iter()
            .zip(it.insert.chars())
            .take_while(|(a, b)| *a == b)
            .count();
        prefix.truncate(n);
        if prefix.is_empty() {
            return None;
        }
    }
    Some(prefix.into_iter().collect())
}

#[derive(Debug, Clone, Default)]
pub struct CompletionPopup {
    items: Vec<Completion>,
    selected: usize,
    from: usize,
    to: usize,
    locked_height: Option<usize>,
}

pub struct VisibleRow<'a> {
    pub kind: CandidateKind,
    pub name: &'a str,
    pub hits: &'a [usize],
    pub detail: &'a str,
    pub selected: bool,
    pub is_dir: bool,
}

impl CompletionPopup {
    pub fn is_open(&self) -> bool {
        !self.items.is_empty()
    }

    pub fn items(&self) -> &[Completion] {
        &self.items
    }

    pub fn locked_height(&self) -> Option<usize> {
        self.locked_height
    }

    pub fn visible(&self, avail: usize) -> Vec<VisibleRow<'_>> {
        let avail = self
            .locked_height
            .map_or(self.items.len(), |h| h)
            .min(avail)
            .min(MAX_VISIBLE);
        if avail == 0 {
            return Vec::new();
        }
        let start = window_start(self.items.len(), avail, self.selected);
        let end = (start + avail).min(self.items.len());
        self.items[start..end]
            .iter()
            .enumerate()
            .map(|(i, c)| VisibleRow {
                kind: c.kind,
                name: &c.name,
                hits: &c.hits,
                detail: &c.detail,
                selected: start + i == self.selected,
                is_dir: c.is_dir,
            })
            .collect()
    }

    pub fn open(&mut self, items: Vec<Completion>, from: usize, to: usize, total: usize) {
        let locked = self.locked_height.unwrap_or(total.clamp(1, MAX_VISIBLE));
        let same = self.items.len() == items.len()
            && self
                .items
                .iter()
                .zip(&items)
                .all(|(a, b)| a.insert == b.insert && a.name == b.name);
        self.selected = if same {
            self.selected.min(items.len().saturating_sub(1))
        } else {
            0
        };
        self.items = items;
        self.from = from;
        self.to = to;
        self.locked_height = Some(locked.max(1));
    }

    pub fn close(&mut self) {
        self.items.clear();
        self.selected = 0;
        self.locked_height = None;
    }

    pub fn move_selection(&mut self, delta: isize) {
        self.selected = step_clamp(self.selected, delta, self.items.len());
    }

    pub fn accept(&mut self) -> Option<Reply> {
        let text = self.items.get(self.selected)?.insert.clone();
        let reply = Reply::Replace {
            from: self.from,
            to: self.to,
            text,
        };
        self.close();
        Some(reply)
    }

    pub fn accept_common_prefix(&mut self, current: &str) -> Option<Reply> {
        if self.items.len() < 2 {
            return None;
        }
        let prefix = common_prefix(&self.items)?;
        if prefix.chars().count() <= current.chars().count() {
            return None;
        }
        Some(Reply::Replace {
            from: self.from,
            to: self.to,
            text: prefix,
        })
    }
}
