// The batch's file transaction: every write and splice gathered per physical file, one snapshot before anything lands, one write per file, a target before the files it cuts from.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::super::license::License;
use super::super::text::{self, Eol};
use super::edit::{Patch, Why};
use super::expand::{Find, Library};
use super::fault::Shell;
use super::judge;
use super::report::Answer;
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::workspace::canonicalize_lenient;

// Which tool's rule a call lands by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    // A whole file replaced: the text lands whatever the parser says.
    Write,
    // Whole lines replaced by anchored line number: a block the parser refuses never lands.
    Splice,
    // Exact unique text spans replaced: a block the parser refuses never lands.
    Edit,
}

// One change a call asks of one file.
#[derive(Debug, Clone)]
pub(crate) enum Change {
    // The file's whole text, as the call sent it after its macros were filled in.
    Write {
        text: String,
    },

    // One unified replacement in the snapshot (from `splice`, `edit`, or a `@@CUT@@` macro).
    Patch {
        patch: Patch,
        // The call whose macro cut these lines out of this file, when that call names another file.
        cut_by: Option<String>,
    },
}

// One item of one call: its changes, and why it had none.
#[derive(Debug, Clone)]
pub(crate) struct Slice {
    // Which item of the call's arguments, 1-based.
    pub(crate) index: usize,

    // Its changes, as positions into its file's own list.
    pub(crate) from: usize,
    pub(crate) to: usize,

    // Why the item could not be read at all.
    pub(crate) why: Option<String>,
}

// What one call asked of the file it names.
#[derive(Debug, Clone)]
pub(crate) struct Asked {
    // The file, as a position into the plan's table; `None` when the call's own path never resolved.
    pub(crate) file: Option<usize>,
    pub(crate) kind: Kind,

    // Its items, in the order it sent them; a whole-file write has one.
    pub(crate) items: Vec<Slice>,

    // Why the call's arguments could not be read at all.
    pub(crate) why: Option<String>,

    // Whether its diagnostics are to be printed whole.
    pub(crate) unfold: bool,
}

// One file the batch touches, as it stood before anything landed.
pub(crate) struct File {
    pub(crate) path: PathBuf,

    // What the disk held, endings and all; empty for a file that does not exist yet.
    pub(crate) raw: String,

    // Its lines as plain text, and the ending its write puts back.
    pub(crate) text: String,
    pub(crate) lines: Vec<String>,
    pub(crate) eol: Eol,

    // Whether the file stood on disk at all.
    pub(crate) exists: bool,

    // The licence this conversation holds over it, and what git knew of it before the batch.
    pub(crate) license: Option<License>,
    pub(crate) git: (bool, bool),

    // Every change on it, in the order the batch sent them.
    pub(crate) changes: Vec<Change>,

    // What became of it, once it lands.
    pub(crate) landed: Option<Landed>,
}

// What one file's landing came to.
pub(crate) struct Landed {
    // The snapshot, and the text as it now stands on disk.
    pub(crate) base: String,
    pub(crate) shown: String,

    // The text written, when the file changed at all.
    pub(crate) written: Option<String>,

    // Per change: where it landed, and why it did not.
    pub(crate) spots: Vec<Option<(usize, usize)>>,
    pub(crate) why: Vec<Option<Why>>,
}

// The lines one call cut out of another file, as that call's own answer shows them.
#[derive(Debug, Clone)]
pub(crate) struct Foreign {
    // The file the lines left, and the range that stood there.
    pub(crate) path: PathBuf,

    // The range it named, 1-based in that file's snapshot, and the lines that stood there.
    pub(crate) first: usize,
    pub(crate) last: usize,
    pub(crate) taken: Vec<String>,

    // Why the deletion did not land; `None` means it did.
    pub(crate) why: Option<String>,
}

// The batch's whole transaction: one row per file it touches, plus its per-batch answers, audit shells, and pending commit message.
#[derive(Default)]
pub(crate) struct Plan {
    pub(crate) files: Vec<File>,
    pub(crate) by_path: BTreeMap<PathBuf, usize>,
    pub(crate) asked: BTreeMap<String, Asked>,

    // The deletions each call took from other files, gathered as those files land.
    pub(crate) foreign: BTreeMap<String, Vec<Foreign>>,
    // What a merged run has already produced for the siblings after it, by call id.
    pub(crate) handed: BTreeMap<String, Answer>,
    // One written call per shell: the audit hangs the batch's check lines there.
    pub(crate) shells: Vec<Shell>,
    // The commit message a batch asked for; the audit commits once its check has passed.
    pub(crate) pending: Option<String>,
}

impl Plan {
    // The row of one file, if this batch touches it.
    pub(crate) fn at(&self, path: &Path) -> Option<usize> {
        self.by_path.get(path).copied()
    }

    // What one call asked of the file it names.
    pub(crate) fn about(&self, call_id: &str) -> Option<&Asked> {
        self.asked.get(call_id)
    }

    // The batch's snapshots, as a macro reads them.
    pub(crate) fn library<'a>(&'a self, cwd: &'a Path) -> Snapshots<'a> {
        Snapshots {
            files: &self.files,
            cwd,
        }
    }
}

// Land one file, and then every file its cuts took lines out of, once each; a file already landed answers from its own record. `None` = the turn was stopped before the write.
pub(crate) fn land(env: &mut Env, index: usize) -> Option<anyhow::Result<()>> {
    if env.run.plan.files[index].landed.is_some() {
        return Some(Ok(()));
    }
    if env.stop.is_stopped() {
        return None;
    }
    // A file is only cut from once the file the cut serves has landed: `drain` lands the targets first, and this call only finds them done.

    let path = env.run.plan.files[index].path.clone();
    let refused = refuse(index, env);
    let outcome = env.workspace.with_write(&path, || {
        let file = &env.run.plan.files[index];
        match refused {
            Some(said) => Ok(Some(refuse_all(file, said))),
            None => judge::land(&judge::Draft {
                path: &file.path,
                text: &file.text,
                raw: &file.raw,
                eol: file.eol,
                changes: &file.changes,
                stop: &env.stop,
                lang_support: env.defaults.lang_support,
            }),
        }
    });
    let landed = match outcome {
        Ok(Some(landed)) => landed,
        Ok(None) => return None,
        Err(e) => return Some(Err(e)),
    };
    env.run.plan.files[index].landed = Some(landed);
    settle_file(env, index);
    // A deletion this file asked for elsewhere is said in that call's answer, since nothing else names the file it left.
    gather(env, index);
    Some(Ok(()))
}

// Land every file whose cuts already have their target landed, until nothing is left: a source file lands after the file it served, never before.
pub(crate) fn drain(env: &mut Env) -> Option<anyhow::Result<()>> {
    loop {
        let mut moved = false;
        for index in 0..env.run.plan.files.len() {
            let file = &env.run.plan.files[index];
            // A file with no change still lands, so every call of the batch has a landing to speak from.
            if file.landed.is_some() {
                continue;
            }
            let ready = file.changes.iter().all(|change| match change {
                Change::Patch {
                    cut_by: Some(call), ..
                } => match env.run.plan.asked.get(call).and_then(|asked| asked.file) {
                    Some(target) if target != index => env.run.plan.files[target].landed.is_some(),
                    _ => true,
                },
                _ => true,
            });
            if ready {
                match land(env, index) {
                    Some(Ok(())) => moved = true,
                    Some(Err(e)) => return Some(Err(e)),
                    None => return None,
                }
            }
        }
        if !moved {
            return Some(Ok(()));
        }
    }
}

// Gather the cuts each call took out of one landed file, so the calling call can show what became of it.
fn gather(env: &mut Env, source: usize) {
    let file = &env.run.plan.files[source];
    let Some(landed) = &file.landed else {
        return;
    };
    let mut out: Vec<(String, Foreign)> = Vec::new();
    for (at, change) in file.changes.iter().enumerate() {
        let Change::Patch { patch, cut_by } = change else {
            continue;
        };
        let Some(call) = cut_by else {
            continue;
        };
        out.push((
            call.clone(),
            Foreign {
                path: file.path.clone(),
                first: patch.from_line,
                last: patch.to_line,
                taken: patch.taken(&file.lines).to_vec(),
                why: landed.why[at].as_ref().map(reason),
            },
        ));
    }
    for (call, one) in out {
        env.run.plan.foreign.entry(call).or_default().push(one);
    }
}

// Every change of one file refused at once, the whole file left untouched.
fn refuse_all(file: &File, said: String) -> Landed {
    Landed {
        base: file.text.clone(),
        shown: file.raw.clone(),
        written: None,
        spots: vec![None; file.changes.len()],
        why: file
            .changes
            .iter()
            .map(|_| Some(Why::Shadowed(said.clone())))
            .collect(),
    }
}

// Why one change was left out, in one line of plain words.
pub(crate) fn reason(why: &Why) -> String {
    match why {
        Why::Overlap => "OVERLAP".to_string(),
        Why::Mismatch(said) | Why::Unparsed(said) | Why::Shadowed(said) => said.clone(),
    }
}

// What one landed file leaves the session holding: a clean landing stamps the licence again, anything left out takes it away.
pub(crate) fn settle_file(env: &mut Env, index: usize) {
    let file = &env.run.plan.files[index];
    let Some(landed) = &file.landed else {
        return;
    };
    let clean = landed.why.iter().all(Option::is_none);
    if landed.written.is_some() {
        env.run.lang.forget(&file.path);
        env.ledger.note(file.path.clone(), file.git);
    }
    if landed.written.is_none() && clean {
        return;
    }
    if clean {
        env.seen.stamp(file.path.clone(), &landed.shown);
    } else {
        env.seen.revoke(&file.path);
    }
}

// One file's snapshot, taken before anything lands: its text, its lines, its ending, and what the session holds over it.
pub(crate) fn snapshot(env: &Env, path: &Path) -> File {
    let (raw, exists) = match std::fs::read_to_string(path) {
        Ok(raw) => (raw, true),
        Err(_) => (String::new(), false),
    };
    let ending = Eol::of(&raw);
    let text = ending.plain(&raw).into_owned();
    let lines = text::lines_of(&text);
    File {
        path: path.to_path_buf(),
        license: env.seen.files.get(path).cloned(),
        git: crate::git::facts(path),
        eol: ending,
        text,
        lines,
        raw,
        exists,
        changes: Vec::new(),
        landed: None,
    }
}

// Whether this file may be written at all, in one line of words.
fn refuse(index: usize, env: &Env) -> Option<String> {
    let file = &env.run.plan.files[index];
    if file.changes.is_empty() {
        return None;
    }
    // A whole-file write stands on the text it sends: no read before it, and no drift on disk since, can refuse it.
    if file
        .changes
        .iter()
        .any(|change| matches!(change, Change::Write { .. }))
    {
        return None;
    }
    let Some(license) = file.license.clone() else {
        return Some(format!(
            "`{}` is unauthorized: it has not been read in this conversation",
            file.path.display()
        ));
    };
    if !license.approval {
        return Some(format!(
            "`{}` is unauthorized: its last batch did not land whole",
            file.path.display()
        ));
    }
    if !license.matches(&file.raw) {
        return Some(format!(
            "`{}` is unauthorized: it changed on disk after it was read; read or grep it again",
            file.path.display()
        ));
    }
    // The disk must still hold what the snapshot took: a save between the snapshot and this write is not the batch's to overwrite.
    match std::fs::read_to_string(&file.path) {
        Ok(now) if now == file.raw => None,
        Ok(_) => Some(format!(
            "`{}` changed on disk while this batch ran; nothing was written",
            file.path.display()
        )),
        Err(_) => Some(format!(
            "`{}` could not be read while this batch ran; nothing was written",
            file.path.display()
        )),
    }
}

// A path as every comparison here reads it.
pub(crate) fn real(path: &Path) -> PathBuf {
    canonicalize_lenient(path)
}

// The batch's snapshots, as a macro reads them: a macro's path resolved against the session's own directory, exactly as the tool's own path is.
pub(crate) struct Snapshots<'a> {
    files: &'a [File],
    cwd: &'a Path,
}

impl Library for Snapshots<'_> {
    fn lines(&self, file: usize) -> &[String] {
        &self.files[file].lines
    }

    fn find(&self, raw: &str) -> Find {
        let asked = std::path::Path::new(raw);
        let named = real(&if asked.is_absolute() {
            asked.to_path_buf()
        } else {
            self.cwd.join(asked)
        });
        match self.files.iter().position(|file| file.path == named) {
            // A macro copies what the conversation has been shown: a file on disk and never read carries no licence, and is refused even where the batch touches it. A file this batch only creates has nothing to show yet, so its lines are reachable.
            Some(file) if self.files[file].license.is_none() && self.files[file].exists => {
                Find::Missing(format!(
                    "`{raw}` has not been read in this conversation; read or grep it before a macro reaches it"
                ))
            }
            Some(file) => Find::File(file),
            None => Find::Missing(format!(
                "`{raw}` is not a file this batch may read: read or grep it first, then name it from the working directory"
            )),
        }
    }
}
