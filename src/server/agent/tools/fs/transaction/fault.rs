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

// Finish every written call's answer with the batch's one check.
pub(crate) fn settle(env: &mut Env, results: &mut [ToolResult]) {
    let stop = env.stop.clone();
    let shells = std::mem::take(&mut env.run.plan.shells);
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
        env.run.plan.pending = None;
        return;
    }
    let checks = gather(&shells, &stop);
    let tests = gather_tests(&shells, &checks, &stop);
    finish(&shells, &checks, &tests, results);
    settle_commit(env, results, &shells, &checks);
}

fn settle_commit(
    env: &mut Env,
    results: &mut [ToolResult],
    shells: &[Shell],
    checks: &[(PathBuf, Check, &'static Checker)],
) {
    if env.run.plan.pending.is_none() {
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
        env.run.plan.pending = None;
        let holder = shells
            .iter()
            .rev()
            .find(|shell| wrote(shell) && holds(results, &shell.call_id));
        match holder {
            Some(shell) => append(results, &shell.call_id, &broken),
            None => {
                if let Some(open) = results.iter().rev().find(|one| one.reason.is_none()) {
                    let call = open.call_id.clone();
                    append(results, &call, &broken);
                }
            }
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
) -> Vec<(PathBuf, &'static Tests, Verdict)> {
    let mut units: Vec<(PathBuf, &'static Tests, Vec<PathBuf>, Vec<String>)> = Vec::new();
    for shell in shells {
        let Some(support) = lang::tests(&shell.file) else {
            continue;
        };
        let Some(root) = (support.unit)(&shell.file) else {
            continue;
        };
        let Ok(text) = std::fs::read_to_string(&shell.file) else {
            continue;
        };
        let table = lang::table(&shell.file, &text);
        let mut ranges: Vec<(usize, usize)> =
            shell.slots.iter().filter_map(|slot| slot.landing).collect();
        if ranges.is_empty() {
            if !shell.seam {
                continue;
            }
            ranges.push((1, text.lines().count().max(1)));
        }
        let found = (support.find)(&shell.file, &text, &table, &ranges);
        if found.is_empty() {
            continue;
        }
        match units.iter_mut().find(|(held, ..)| *held == root) {
            Some((_, _, files, names)) => {
                if !files.contains(&shell.file) {
                    files.push(shell.file.clone());
                }
                for name in found {
                    if !names.contains(&name) {
                        names.push(name);
                    }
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

// The audit's pure half: every diagnostic lands once — under the edit whose lines it hit, under the write that replaced the whole file, or in the unit's own list.
pub(crate) fn finish(
    shells: &[Shell],
    checks: &[(PathBuf, Check, &'static Checker)],
    tests: &[(PathBuf, &'static Tests, Verdict)],
    results: &mut [ToolResult],
) {
    let unfold = shells.iter().any(|shell| shell.unfold);
    let mut report: Vec<String> = Vec::new();
    let mut inserts: Vec<(String, usize, Vec<String>)> = Vec::new();
    let mut covered: BTreeMap<PathBuf, (String, Table)> = BTreeMap::new();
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
                    place(root, shells, fault, &mut inserts, &mut lones, &mut covered);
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
            place(
                root,
                shells,
                fault,
                &mut inserts,
                &mut lones.0,
                &mut covered,
            );
        }
        for fault in warns {
            place(
                root,
                shells,
                fault,
                &mut inserts,
                &mut lones.1,
                &mut covered,
            );
        }

        report.push(head(&name, faults.len(), warns.len()));
        report.extend(listing(&lones.0, &lones.1, unfold));
    }

    inserts.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    for (call_id, at, lines) in &inserts {
        insert(results, call_id, *at, lines);
    }

    report.extend(tested);

    if let Some(holder) = shells
        .iter()
        .rev()
        .find(|shell| wrote(shell) && holds(results, &shell.call_id))
    {
        append(results, &holder.call_id, &report);
    }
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
    groups: &mut Vec<(String, usize, Vec<String>)>,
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
        group(groups, &call_id, at, vec![hanging(fault)]);
        return;
    }
    if let Some(shell) = mine().rev().find(|shell| shell.seam) {
        let at = shell.slots.first().map_or(0, |slot| slot.insert_at);
        group(groups, &shell.call_id, at, seam_block(root, fault, covered));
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

fn one(fault: &Fault) -> String {
    let mut line = format!("  {}:{}: {}", fault.file, fault.line, fault.message);
    if !fault.helps.is_empty() {
        let _ = write!(line, " | help: {}", fault.helps.join("; "));
    }
    line
}

fn hanging(fault: &Fault) -> String {
    let mut line = format!("  ! line {}: {}", fault.line, fault.message);
    if !fault.helps.is_empty() {
        let _ = write!(line, " | help: {}", fault.helps.join("; "));
    }
    line
}

fn seam_block(
    root: &Path,
    fault: &Fault,
    covered: &mut BTreeMap<PathBuf, (String, Table)>,
) -> Vec<String> {
    let mut out = vec![format!("--- {}:{} ---", fault.file, fault.line)];
    let full = root.join(&fault.file);
    let (source, table) = covered.entry(full.clone()).or_insert_with(|| {
        let text = std::fs::read_to_string(&full).unwrap_or_default();
        let table = lang::table(&full, &text);
        (text, table)
    });
    out.extend(seam(source, table, fault.line));
    for help in &fault.helps {
        out.push(format!("! {help}"));
    }
    out
}

fn covers(slot: &Slot, line: usize) -> bool {
    matches!(slot.landing, Some((first, last)) if first <= line && line <= last)
}

fn group(
    groups: &mut Vec<(String, usize, Vec<String>)>,
    call_id: &str,
    at: usize,
    lines: Vec<String>,
) {
    match groups
        .iter_mut()
        .find(|(call, held, _)| call.as_str() == call_id && *held == at)
    {
        Some((_, _, held)) => held.extend(lines),
        None => groups.push((call_id.to_string(), at, lines)),
    }
}

fn slot<'a>(results: &'a mut [ToolResult], call_id: &str) -> Option<&'a mut ToolResult> {
    results
        .iter_mut()
        .find(|result| result.call_id == call_id && result.reason.is_none())
}

fn insert(results: &mut [ToolResult], call_id: &str, at: usize, lines: &[String]) {
    if lines.is_empty() {
        return;
    }
    let Some(result) = slot(results, call_id) else {
        return;
    };
    let mut lines_buf = text::lines_of(&result.result);
    let at = at.min(lines_buf.len());
    for (offset, line) in lines.iter().enumerate() {
        lines_buf.insert(at + offset, line.clone());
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
