// The batch's shared audit: one check per written unit, run by its own language after the last write. A fault on a written edit hangs under it; the unit's report rides on the last written answer.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::commit;
use crate::platform::stop::Stop;
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolResult;
use crate::server::agent::tools::fs::item;
use crate::server::agent::tools::fs::lang::graph::view;
use crate::server::agent::tools::fs::lang::verdict::{Check, Fault, Unparsed, Verdict};
use crate::server::agent::tools::fs::lang::{self, Checker, Table, Tests};
use crate::server::agent::tools::fs::skeleton::{self, fold};
use crate::server::agent::tools::fs::text;

// How many diagnostics one folded report lists.
const FAULTS: usize = 12;

// Where the batch's audit hangs one written call's check lines.
#[derive(Clone)]
pub(crate) struct Slot {
    // The lines the edit now occupies in the written file.
    pub(crate) landing: Option<(usize, usize)>,
    // The line of the answer's text the audit's lines hang after.
    pub(crate) insert_at: usize,
}

// One written call, as the batch's audit sees it.
#[derive(Clone)]
pub(crate) struct Shell {
    // The call whose answer the audit finishes.
    pub(crate) call_id: String,
    // The written file, as the compiler names it against its crate root.
    pub(crate) mine: String,
    // The crate the written file belongs to.
    pub(crate) root: PathBuf,
    // The written file itself.
    pub(crate) file: PathBuf,
    pub(crate) unfold: bool,
    // The whole file was written: the fault's own seam stands under the answer.
    pub(crate) seam: bool,
    // Where the audit's lines hang.
    pub(crate) slots: Vec<Slot>,
}

// A file that did not parse: the parser's verdict is the whole report.
pub(crate) fn unparsed(why: &Unparsed) -> String {
    let at = match (why.line, why.column) {
        (Some(line), Some(column)) => format!(" line {line}:{column}:"),
        (Some(line), None) => format!(" line {line}:"),
        _ => String::new(),
    };
    format!("[i] fmt · not parsed:{at} {}", why.message)
}

// Per-batch audit state: registered audit shells and any queued `.commitmessage`.
#[derive(Default)]
pub(crate) struct Audit {
    pub(crate) shells: Vec<Shell>,
    pub(crate) pending: Option<String>,
}

// Register one call's audit shell for batch-end static checking and targeted tests.
pub(crate) fn push_shell(
    env: &mut Env,
    call_id: &str,
    path: &Path,
    unfold: bool,
    seam: bool,
    slots: Vec<Slot>,
) {
    if !env.defaults.lang_support || slots.is_empty() {
        return;
    }
    let Some((root, shown)) = audit_home(path) else {
        return;
    };
    env.run.audit.shells.push(Shell {
        call_id: call_id.to_string(),
        mine: shown,
        root,
        file: path.to_path_buf(),
        unfold,
        seam,
        slots,
    });
}

fn audit_home(path: &Path) -> Option<(PathBuf, String)> {
    if let Some(checker) = lang::checker(path) {
        let root = (checker.unit)(path)?;
        let shown = (checker.shown)(&root, path);
        return Some((root, shown));
    }
    let support = lang::tests(path)?;
    let root = (support.unit)(path)?;
    let shown = lang::graph::view::rel(&root, path);
    Some((root, shown))
}

// Finish every written call's answer with the batch's one check.
pub(crate) fn settle(env: &mut Env, results: &mut [ToolResult]) {
    let stop = env.stop.clone();
    let shells = std::mem::take(&mut env.run.audit.shells);
    if !env.defaults.lang_support || shells.is_empty() {
        settle_commit(env, results, &[], &[]);
        return;
    }
    if stop.is_stopped() {
        let note = [
            "[i] check · interrupted".to_string(),
            "[i] test · interrupted".to_string(),
        ];
        for shell in &shells {
            if wrote(shell) {
                append(results, &shell.call_id, &note);
            }
        }
        env.run.audit.pending = None;
        return;
    }
    let mut covered: BTreeMap<PathBuf, (String, Table)> = BTreeMap::new();
    let checks = gather(&shells, &stop);
    let tests = gather_tests(&shells, &checks, &stop, &mut covered);
    finish(&shells, &checks, &tests, results, &mut covered);
    settle_commit(env, results, &shells, &checks);
}

fn settle_commit(
    env: &mut Env,
    results: &mut [ToolResult],
    shells: &[Shell],
    checks: &[(PathBuf, Check, &'static Checker)],
) {
    if env.run.audit.pending.is_none() {
        return;
    }
    let broken: Vec<String> = checks
        .iter()
        .filter_map(|(root, check, checker)| match check {
            Check::Faults { faults, .. } if !faults.is_empty() => Some(format!(
                "[i] commit · not committed: {} has {} error(s); fix them, then write `.commitmessage` again",
                (checker.title)(root),
                faults.len()
            )),
            _ => None,
        })
        .collect();
    if !broken.is_empty() {
        env.run.audit.pending = None;
        if let Some(shell) = last_holder(shells, results) {
            append(results, &shell.call_id, &broken);
        } else if let Some(open) = results.iter().rev().find(|one| one.reason.is_none()) {
            let call = open.call_id.clone();
            append(results, &call, &broken);
        }
        return;
    }
    let lines = commit::commit(env);
    if lines.is_empty() {
        return;
    }
    if let Some(result) = results.iter_mut().rev().find(|one| one.reason.is_none()) {
        let call = result.call_id.clone();
        append(results, &call, &lines);
    }
}

fn gather(shells: &[Shell], stop: &Arc<Stop>) -> Vec<(PathBuf, Check, &'static Checker)> {
    let mut units: Vec<(PathBuf, &'static Checker, Vec<PathBuf>)> = Vec::new();
    for shell in shells {
        let Some(checker) = lang::checker(&shell.file) else {
            continue;
        };
        match units.iter_mut().find(|(root, ..)| *root == shell.root) {
            Some((_, _, files)) => {
                if !files.contains(&shell.file) {
                    files.push(shell.file.clone());
                }
            }
            None => units.push((shell.root.clone(), checker, vec![shell.file.clone()])),
        }
    }
    units
        .into_iter()
        .map(|(root, checker, files)| {
            let check = (checker.run)(&root, &files, stop);
            (root, check, checker)
        })
        .collect()
}

fn gather_tests(
    shells: &[Shell],
    checks: &[(PathBuf, Check, &'static Checker)],
    stop: &Arc<Stop>,
    covered: &mut BTreeMap<PathBuf, (String, Table)>,
) -> Vec<(PathBuf, &'static Tests, Verdict)> {
    let mut units: Vec<(PathBuf, &'static Tests, Vec<PathBuf>, Vec<String>)> = Vec::new();
    for shell in shells {
        let Some(support) = lang::tests(&shell.file) else {
            continue;
        };
        let Some(root) = (support.unit)(&shell.file) else {
            continue;
        };
        let Some((text, table)) = cached_table(covered, &shell.file) else {
            continue;
        };
        let mut ranges: Vec<(usize, usize)> =
            shell.slots.iter().filter_map(|slot| slot.landing).collect();
        if ranges.is_empty() {
            if !shell.seam {
                continue;
            }
            ranges.push((1, text.lines().count().max(1)));
        }
        let found = (support.find)(&shell.file, text, table, &ranges);
        if found.is_empty() {
            continue;
        }
        match units.iter_mut().find(|(held, ..)| *held == root) {
            Some((_, _, files, names)) => {
                push_unique(files, shell.file.clone());
                for name in found {
                    push_unique(names, name);
                }
            }
            None => units.push((root, support, vec![shell.file.clone()], found)),
        }
    }
    units
        .into_iter()
        .map(|(root, support, files, names)| {
            let broken = checks.iter().any(|(held, check, _)| {
                *held == root && matches!(check, Check::Faults { faults, .. } if !faults.is_empty())
            });
            let verdict = if broken {
                Verdict::Unchecked("check did not pass".to_string())
            } else {
                (support.run)(&root, &files, &names, stop)
            };
            (root, support, verdict)
        })
        .collect()
}

fn push_unique<T: PartialEq>(list: &mut Vec<T>, item: T) {
    if !list.contains(&item) {
        list.push(item);
    }
}

fn cached_table<'a>(
    covered: &'a mut BTreeMap<PathBuf, (String, Table)>,
    path: &Path,
) -> Option<&'a (String, Table)> {
    if !covered.contains_key(path) {
        let text = std::fs::read_to_string(path).ok()?;
        let table = lang::table(path, &text);
        covered.insert(path.to_path_buf(), (text, table));
    }
    covered.get(path)
}

// The audit's pure half: every diagnostic lands once — under the edit whose lines it hit, under the write that replaced the whole file, or in the unit's own list.
fn finish(
    shells: &[Shell],
    checks: &[(PathBuf, Check, &'static Checker)],
    tests: &[(PathBuf, &'static Tests, Verdict)],
    results: &mut [ToolResult],
    covered: &mut BTreeMap<PathBuf, (String, Table)>,
) {
    let unfold = shells.iter().any(|shell| shell.unfold);
    let mut report: Vec<String> = Vec::new();
    let mut inserts: BTreeMap<(String, usize), Vec<String>> = BTreeMap::new();
    let mut tested: Vec<String> = Vec::new();

    for (root, support, verdict) in tests {
        let name = (support.title)(root);
        match verdict {
            Verdict::Unchecked(why) => {
                tested.push(format!("[i] test · {name} not run: {why}"));
            }
            Verdict::Passed { ran, note } => {
                tested.push(format!("[i] test · {name} {ran} passed"));
                if let Some(note) = note {
                    tested.push(format!("[i] test · {name}: {note}"));
                }
            }
            Verdict::Failed {
                faults,
                summary: said,
            } => {
                let mut lones: Vec<Fault> = Vec::new();
                for fault in faults {
                    place(root, shells, fault, &mut inserts, &mut lones, covered);
                }
                tested.push(format!("[i] test · {name}: {said}"));
                tested.extend(listing(&lones, &[], unfold));
            }
        }
    }

    for (root, check, checker) in checks {
        let name = (checker.title)(root);
        let (faults, warns) = match check {
            Check::Clean => {
                report.push(format!("[i] check · {name}: clean"));
                continue;
            }
            Check::Unchecked(why) => {
                report.push(format!("[i] check · {name}: not type-checked: {why}"));
                continue;
            }
            Check::Faults { faults, warns } => (faults, warns),
        };

        let mut lones: (Vec<Fault>, Vec<Fault>) = (Vec::new(), Vec::new());
        for fault in faults {
            place(root, shells, fault, &mut inserts, &mut lones.0, covered);
        }
        for fault in warns {
            place(root, shells, fault, &mut inserts, &mut lones.1, covered);
        }

        report.push(head(&name, faults.len(), warns.len()));
        report.extend(listing(&lones.0, &lones.1, unfold));
    }

    // Apply all insertions per call in reverse line order with one split/join per call.
    let mut by_call: BTreeMap<String, Vec<(usize, Vec<String>)>> = BTreeMap::new();
    for ((call_id, at), lines) in inserts {
        by_call.entry(call_id).or_default().push((at, lines));
    }
    for (call_id, mut list) in by_call {
        list.sort_by(|a, b| b.0.cmp(&a.0));
        insert_batch(results, &call_id, &list);
    }

    report.extend(tested);

    if let Some(holder) = last_holder(shells, results) {
        append(results, &holder.call_id, &report);
    }
}

fn last_holder<'a>(shells: &'a [Shell], results: &[ToolResult]) -> Option<&'a Shell> {
    shells
        .iter()
        .rev()
        .find(|shell| wrote(shell) && holds(results, &shell.call_id))
}

fn wrote(shell: &Shell) -> bool {
    shell.seam || shell.slots.iter().any(|slot| slot.landing.is_some())
}

fn holds(results: &[ToolResult], call_id: &str) -> bool {
    results
        .iter()
        .any(|result| result.call_id == call_id && result.reason.is_none())
}

fn place(
    root: &Path,
    shells: &[Shell],
    fault: &Fault,
    groups: &mut BTreeMap<(String, usize), Vec<String>>,
    lone: &mut Vec<Fault>,
    covered: &mut BTreeMap<PathBuf, (String, Table)>,
) {
    let mine = || {
        shells
            .iter()
            .filter(move |shell| shell.root == *root && shell.mine == fault.file)
    };
    if let Some((call_id, at)) = mine().find_map(|shell| {
        let slot = shell.slots.iter().find(|slot| covers(slot, fault.line))?;
        Some((shell.call_id.clone(), slot.insert_at))
    }) {
        groups
            .entry((call_id, at))
            .or_default()
            .push(hanging(fault));
        return;
    }
    if let Some(shell) = mine().rev().find(|shell| shell.seam) {
        let at = shell.slots.first().map_or(0, |slot| slot.insert_at);
        groups
            .entry((shell.call_id.clone(), at))
            .or_default()
            .extend(seam_block(root, fault, covered));
        return;
    }
    lone.push(fault.clone());
}

fn head(name: &str, faults: usize, warns: usize) -> String {
    let mut counts: Vec<String> = Vec::new();
    if faults > 0 {
        counts.push(view::plural(faults, "error"));
    }
    if warns > 0 {
        counts.push(view::plural(warns, "warn"));
    }
    format!("[i] check · {name}: {}", counts.join(", "))
}

fn listing(faults: &[Fault], warns: &[Fault], unfold: bool) -> Vec<String> {
    let lines: Vec<String> = faults.iter().chain(warns.iter()).map(one).collect();
    if unfold || lines.len() <= FAULTS {
        return lines;
    }
    let mut out: Vec<String> = lines[..FAULTS].to_vec();
    out.push(format!(
        "[+{} more faults: set `unfold` true to list them]",
        lines.len() - FAULTS
    ));
    out
}

fn format_fault(prefix: String, fault: &Fault) -> String {
    let mut line = format!("{prefix}{}", fault.message);
    if !fault.helps.is_empty() {
        let _ = write!(line, " | help: {}", fault.helps.join("; "));
    }
    line
}

fn one(fault: &Fault) -> String {
    format_fault(format!("  {}:{}: ", fault.file, fault.line), fault)
}

fn hanging(fault: &Fault) -> String {
    format_fault(format!("  ! line {}: ", fault.line), fault)
}

fn seam_block(
    root: &Path,
    fault: &Fault,
    covered: &mut BTreeMap<PathBuf, (String, Table)>,
) -> Vec<String> {
    let mut out = vec![format!("--- {}:{} ---", fault.file, fault.line)];
    let full = root.join(&fault.file);
    if let Some((source, table)) = cached_table(covered, &full) {
        out.extend(seam(source, table, fault.line));
    }
    for help in &fault.helps {
        out.push(format!("! {help}"));
    }
    out
}

fn covers(slot: &Slot, line: usize) -> bool {
    matches!(slot.landing, Some((first, last)) if first <= line && line <= last)
}

fn slot<'a>(results: &'a mut [ToolResult], call_id: &str) -> Option<&'a mut ToolResult> {
    results
        .iter_mut()
        .find(|result| result.call_id == call_id && result.reason.is_none())
}

fn insert_batch(results: &mut [ToolResult], call_id: &str, entries: &[(usize, Vec<String>)]) {
    let Some(result) = slot(results, call_id) else {
        return;
    };
    let mut lines_buf = text::lines_of(&result.result);
    for (at, lines) in entries {
        if lines.is_empty() {
            continue;
        }
        let pos = (*at).min(lines_buf.len());
        for (offset, line) in lines.iter().enumerate() {
            lines_buf.insert(pos + offset, line.clone());
        }
    }
    result.result = lines_buf.join("\n");
}

fn append(results: &mut [ToolResult], call_id: &str, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let Some(result) = slot(results, call_id) else {
        return;
    };
    let mut buf = result.result.clone();
    buf.push('\n');
    for line in lines {
        buf.push('\n');
        buf.push_str(line);
    }
    result.result = buf;
}

fn seam(source: &str, table: &Table, line: usize) -> Vec<String> {
    let raw: Vec<&str> = source.lines().collect();
    let mut out: Vec<String> = Vec::new();
    let width = skeleton::width(raw.len());
    if let Some(found) = item::innermost(table, line.saturating_sub(1)) {
        out.push(format!(
            "in: {} ({}..{})",
            found.head(),
            found.first(),
            found.last()
        ));
    }
    out.extend(fold::seam(&raw, line, line, width));
    out
}
