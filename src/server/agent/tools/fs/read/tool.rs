// The `read` tool: files by line numbers, directories by name.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context as _, Result, anyhow, bail};
use serde_json::{Value, json};

use super::{dir, items};
use crate::platform::stop::Stop;
use crate::server::agent::request::contract::ItemOk;
use crate::server::agent::request::message::ImagePart;
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::halt::INTERRUPTED;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::contract::view::CallRecord;
use crate::server::agent::tools::fs::lang::graph::{self, Loader, Scope, Subject};
use crate::server::agent::tools::fs::lang::{self, Table};
use crate::server::agent::tools::fs::mask;
use crate::server::agent::tools::fs::skeleton;
use crate::server::agent::tools::fs::sniff;
use crate::server::agent::tools::fs::splice::TOOL as SPLICE;
use crate::server::agent::tools::spec::{Args, Item, Kind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;
use base64::Engine as _;

const FILES: usize = 0;

// A source file's own budget: 800 lines, 256 KiB.
const MAX_LINES_SOURCE: usize = 800;
const MAX_BYTES_SOURCE: usize = 256 * 1024;

// Every other file's budget: 200 lines, 64 KiB.
const MAX_LINES: usize = 200;
const MAX_BYTES: usize = 64 * 1024;

// An image's byte cap: a bigger file fails with the cap named.
const MAX_IMAGE_BYTES: u64 = 4 * 1024 * 1024;

// A file past this size is refused rather than streamed: one line of it could still fill memory.
const MAX_STREAM_BYTES: u64 = 16 * 1024 * 1024;

const FILE_FIELDS: &[Param] = &[
    Param::new(
        "path",
        Kind::Text,
        "File or directory path. Actively use `:!skeleton` (e.g. `\"src/lib.rs:!skeleton\"`) to get a whole file's structural outline with line numbers before reading details, or `:!item` (e.g. `\"src/lib.rs:!item\"`, paired with `start` as the block header) to fetch a complete function/struct/section by name.",
    ),
    Param::df(
        "start",
        Kind::Text,
        "String parameter (default: `\"1\"`). Pass a 1-based line number string (e.g. `\"1\"`, `\"120\"`) for window reads, or pass a block header string (e.g. `\"pub fn open\"`) when `path` ends with `:!item`.",
        "1",
    ),
    Param::new(
        "limit",
        Kind::Text,
        "String parameter. Max lines to return in window mode as a positive integer string (e.g. `\"200\"`, capped at 800 for source/config files, 200 for Markdown and plain text).",
    ),
];

const PARAMS: &[Param] = &[Param::new(
    "files",
    Kind::Objects(FILE_FIELDS),
    "Array of read target objects (`[{path, start?, limit?}, ...]`). Always batch multiple files, directories, or `:!skeleton`/`:!item` lookups into this single array in one call instead of issuing separate `read` calls. Each element's failure is isolated and does not abort the rest.",
)];

pub(crate) const TOOL: Tool = Tool {
    name: "read",
    about: "Part of the FS family (`read`, `grep`, `splice`/`edit`, `write`). Batch-reads an array of files or directories and grants edit/delete authorization for every file read. Actively use `:!skeleton` to outline unfamiliar or large files and `:!item` to extract exact line-numbered blocks by header—do NOT guess line ranges or fall back to shell `cat`/`sed`/`awk`/`grep`.",
    fields: "Input `files` is an array of target objects—always batch multiple reads into one call. Output opens each entry with `==> <path>` (directories include entry counts), and any truncation footer appears at the end.\n\
             - `:!skeleton` mode (USE ACTIVELY for large/unfamiliar files): Append `:!skeleton` to `path` (e.g. `path: \"src/lib.rs:!skeleton\"`) before reading a large or unfamiliar file in full. Built specifically for large-file optimization: instead of burning context on hundreds of lines of implementation bodies, `:!skeleton` strips the noise and gives you the whole file's structural layout, function/control flow, and exact 1-based line numbers at a glance—then follow up with `:!item` (or a targeted range) on only the parts you need.\n\
             - `:!item` mode (USE ACTIVELY for targeted reading): Append `:!item` to `path` and set `start` to the block header (e.g. `path: \"src/lib.rs:!item\"`, `start: \"pub fn open\"`) whenever you know the symbol/function/heading you want (from `:!skeleton`, `grep`, or module exports). It returns every matching block whole with every line numbered, ready for `splice`—no manual line-range guessing needed.\n\
             - Window / File mode: Programming/script source and structured data/config files default to an 800-line / 256 KiB cap with structural parsing (key line numbers under `splice`); structured prose documents (e.g. Markdown) and unparsed plain text/logs cap at 200 lines / 64 KiB (plain text supports window reads only). Files with module or reference graphs append a neighbourhood view (`exports`, dependencies, callers) once per module or on entry files. Images return raw image data only (<= 4 MiB, requires vision).\n\
             - Directory mode: Lists immediate children (files with line counts) plus one level deeper, at the session's directory or at the top-level directory of the temp dir the target sits in, and inside its source tree; collapsing folders with 10+ files into counts. Up-to-date uppercase docs show `(latest)`; user-maintained docs show `(persistent)`.",
    params: PARAMS,
    run,
    summary,
};

// Read every named path, answering in the call's order.
fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    let items = args.objects(FILES)?;
    anyhow::ensure!(!items.is_empty(), "`files` must name at least one path");

    let total = items.len();
    // Resolve first: the module view folds a child that this same call reads.
    let mut targets: Vec<Result<Said>> = Vec::with_capacity(total);
    for item in &items {
        targets.push(said(env, item));
    }
    let batch: BTreeSet<PathBuf> = targets
        .iter()
        .filter_map(|one| one.as_ref().ok().map(|held| held.path.clone()))
        .collect();

    let mut out = String::new();
    let mut outcomes: Vec<ItemOk> = Vec::with_capacity(total);
    let mut failed = 0usize;
    let mut images: Vec<ImagePart> = Vec::new();

    // Every file this call showed, with the spans its own language stained in it.
    let mut stained: Vec<Value> = Vec::new();
    for (item, target) in items.iter().zip(targets) {
        // A stop ends the batch here: what earlier paths answered stands, and the rest are named by the front door.
        if env.stop.is_stopped() {
            break;
        }
        let result = match target {
            Ok(held) => match &held.mode {
                Mode::Item(wanted) => {
                    named(env, &batch, &held.path, &held.shown, wanted, &mut stained)
                }
                Mode::Window => block(env, &batch, item, &held, false, &mut stained),
                Mode::Skeleton => block(env, &batch, item, &held, true, &mut stained),
            },
            Err(e) => Err(e),
        };
        match result {
            Ok((text, attached)) => {
                // An image is its part alone: nothing of it is text.
                if !text.is_empty() {
                    if !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str(&text);
                }
                images.extend(attached);
                outcomes.push(ItemOk::ok());
            }
            Err(e) => {
                // One path's failure is that path's own: the rest still run and still answer.
                failed += 1;
                let path = item.text("path").unwrap_or_else(|_| item.label());
                if !out.is_empty() {
                    out.push('\n');
                }
                let _ = write!(out, "{}[error: {e:#}]", header(&path));
                outcomes.push(ItemOk::failed(format!("{e:#}")));
            }
        }
    }
    // A stop leaves the paths it never reached answered all the same: one item each, so the call keeps the shape its arguments named.
    while outcomes.len() < total {
        outcomes.push(ItemOk::failed(INTERRUPTED));
    }
    let mut produced = ToolOutput::text(out);
    produced.items = outcomes;
    produced.images = images;
    if !stained.is_empty() {
        produced.memo = Some(json!({ "spans": stained }));
    }
    if failed > 0 {
        produced = produced.failure(format!("{failed} of {total} paths failed"));
    }
    Ok(produced)
}

// How one path is shown: its window whole, one block the call names, or the key lines alone.
enum Mode {
    Window,
    Item(String),
    Skeleton,
}

// One path as the call wrote it, with the real path it stands for and the mode it carries.
struct Said {
    path: PathBuf,
    shown: String,
    mode: Mode,
}

// The path a call named, and how it is shown.
fn said(env: &Env, item: &Item) -> Result<Said> {
    let raw = item.text("path")?;
    anyhow::ensure!(!raw.trim().is_empty(), "`{}` has no path", item.label());
    let (named, mode) = way(&raw, item)?;
    Ok(Said {
        path: env.workspace.resolve_any(&named, true)?,
        shown: raw,
        mode,
    })
}

// One call's path and its mode: a `:!item` or `:!skeleton` suffix names the mode, and a suffix that names neither is that item's error.
fn way(raw: &str, item: &Item) -> Result<(String, Mode)> {
    let Some(at) = raw.rfind(":!") else {
        return Ok((raw.to_string(), Mode::Window));
    };
    let (named, suffix) = raw.split_at(at);
    let mode = match &suffix[2..] {
        "item" => Mode::Item(item.text("start")?),
        "skeleton" => Mode::Skeleton,
        other => bail!(
            "`{}` ends in `:!{other}`, which names no mode: a path takes `:!item` or `:!skeleton`",
            item.label()
        ),
    };
    Ok((named.to_string(), mode))
}

// The 1-based line a window starts on. `start` is text so that `:!item` can carry a block header instead, and a number is all a window accepts.
fn start(item: &Item) -> Result<usize> {
    let raw = item.text("start")?;
    let at = raw.trim().parse::<usize>().map_err(|_| {
        anyhow!(
            "`{}.start` must be a line number; only `:!item` takes a block header",
            item.label()
        )
    })?;
    anyhow::ensure!(at >= 1, "`{}.start` is 1-based", item.label());
    Ok(at)
}

fn named(
    env: &mut Env,
    batch: &BTreeSet<PathBuf>,
    path: &Path,
    shown: &str,
    wanted: &str,
    stained: &mut Vec<Value>,
) -> Result<(String, Vec<ImagePart>)> {
    let mut text = header(shown);
    let (answer, spans) = items::answer(env, path, wanted, batch)?;
    for (file, spans) in spans {
        stained.push(json!({ "path": file.display().to_string(), "spans": lang::spans(&spans) }));
    }
    text.push_str(&answer);
    Ok((text, Vec::new()))
}

// One answer's line of a batch, and its own signpost when alone: every answer names its path.
pub(super) fn header(raw: &str) -> String {
    format!("==> {raw}\n")
}

// A body under its own header.
pub(super) fn titled(raw: &str, text: &str) -> String {
    format!("{}{text}", header(raw))
}

// An image's answer, when the file is one and this session's model can see: the bytes as a part, and no text at all. A non-image, or a model without vision, answers `None`.
fn image(env: &Env, path: &Path) -> Result<Option<ImagePart>> {
    let Some(format) = sniff::detect(path)? else {
        return Ok(None);
    };
    anyhow::ensure!(
        env.vision,
        "the session's model takes no images: `{}` answers text only",
        path.display()
    );
    let meta = std::fs::metadata(path).context("failed to read image")?;
    anyhow::ensure!(
        meta.len() <= MAX_IMAGE_BYTES,
        "the image is {} KiB; the cap is {} KiB",
        meta.len().div_ceil(1024),
        MAX_IMAGE_BYTES / 1024,
    );
    let bytes = std::fs::read(path).context("failed to read image")?;
    let data = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(Some(ImagePart {
        format: format.to_string(),
        data,
    }))
}

// The lines one item may take: the file's own cap, or what the call named when that is smaller.
fn window(item: &Item, cap: usize) -> Result<usize> {
    match item.opt_str("limit")? {
        None => Ok(cap),
        Some(raw) => {
            let n = raw.trim().parse::<usize>().map_err(|_| {
                anyhow!("`{}.limit` must be a positive integer string", item.label())
            })?;
            anyhow::ensure!(n >= 1, "`{}.limit` must be at least 1", item.label());
            Ok(n.min(cap))
        }
    }
}

// One path's answer: a listing, or a body with its module view.
fn block(
    env: &mut Env,
    batch: &BTreeSet<PathBuf>,
    item: &Item,
    held: &Said,
    key_only: bool,
    stained: &mut Vec<Value>,
) -> Result<(String, Vec<ImagePart>)> {
    let path = held.path.as_path();
    let raw = held.shown.as_str();
    let offset = start(item)?;
    if env.lang.is_dir(path) {
        anyhow::ensure!(
            !key_only,
            "`:!skeleton` names one file; a directory answers its own listing"
        );
        let (counts, body) =
            dir::listing(path, &env.workspace.cwd(), &env.persistent_docs, &env.lang)?;
        return Ok((titled(&format!("{raw}  {counts}"), &body), Vec::new()));
    }

    if let Some(image) = image(env, path)? {
        return Ok((String::new(), vec![image]));
    }

    let splice = env.allows(SPLICE.name);
    let language = lang::owner(path);
    let source = language.is_some_and(|one| one.source);
    // A sorted language is read whole so its key lines can be numbered.
    let limit = window(item, if source { MAX_LINES_SOURCE } else { MAX_LINES })?;
    let max_bytes = if source { MAX_BYTES_SOURCE } else { MAX_BYTES };
    let whole = if language.is_some() {
        env.lang.read(path)
    } else {
        None
    };

    let body = match &whole {
        Some(text) => {
            let lines: Vec<&str> = text.lines().collect();
            let total = lines.len();
            let table = env.lang.table(path, text);
            // A window draws every line it holds; a skeleton keeps the ones its table draws as structure.
            let drawn: Vec<Option<&str>> = if key_only {
                (0..total)
                    .map(|at| table.in_skeleton(at).then(|| lines[at]))
                    .collect()
            } else {
                lines.iter().copied().map(Some).collect()
            };
            // A skeleton numbers every line it draws, since a key line with no number says nothing; a window numbers what a change may name.
            let numbers = if key_only {
                Numbers::All
            } else if splice {
                Numbers::Table(&table)
            } else {
                Numbers::None
            };
            assemble(
                offset,
                total,
                limit,
                drawn.iter().skip(offset.saturating_sub(1)).copied(),
                &numbers,
                max_bytes,
            )
        }
        None => {
            anyhow::ensure!(
                !key_only,
                "`:!skeleton` requires a supported structured file; this file type has no structural outline"
            );
            let streamed = streamed(path, offset, limit, max_bytes, &env.stop)?;
            let numbers = if splice { Numbers::All } else { Numbers::None };
            let lines = streamed.lines.iter().map(|line| Some(line.as_str()));
            assemble(offset, streamed.total, limit, lines, &numbers, max_bytes)
        }
    };

    if let Some(text) = &whole {
        env.seen.stamp(path.to_path_buf(), text);
    }

    // The body, then the module view, then the footer: what was left out comes last.
    let mut text = body.text;

    // A skeleton stands alone: its numbers already say where every piece closes.
    if !key_only
        && let Some(graph) = lang::module_graph(path)
        && let Some(whole) = &whole
        && let Some(unit) = graph::unit(graph, &env.lang, path)
    {
        let subject = Subject {
            file: path,
            text: Arc::clone(whole),
            scope: Scope::Whole,
        };
        let is_entry = unit.entry.as_deref() == Some(path);
        if is_entry {
            text.push_str(&sketch(graph, &env.lang, &subject, batch));
            env.seen.dirs.insert(unit.place);
        } else if env.seen.dirs.insert(unit.place) {
            text.push_str(&sketch(graph, &env.lang, &subject, batch));
        }
    }

    if let Some(status) = &body.status {
        text.push_str(status);
        text.push('\n');
    }

    if let Some(whole) = &whole
        && let Some(one) = stained_window(path, whole, offset, body.last)
    {
        stained.push(one);
    }
    Ok((titled(raw, &text), Vec::new()))
}

// One file's stains, kept to the lines this window drew: the module view and the footer below them are no part of its text.
fn stained_window(path: &Path, text: &str, first: usize, last: usize) -> Option<Value> {
    let spans: Vec<lang::Stained> = lang::stains(path, text)
        .into_iter()
        .filter(|one| one.line >= first && one.line <= last)
        .collect();
    (!spans.is_empty())
        .then(|| json!({ "path": path.display().to_string(), "spans": lang::spans(&spans) }))
}

// One file's neighbourhood, printed and bounded on its own.
pub(super) fn sketch(
    graph: &lang::ModuleGraph,
    loader: &Loader,
    subject: &Subject<'_>,
    batch: &BTreeSet<PathBuf>,
) -> String {
    let around = graph::build(graph, loader, subject);
    let mut text = String::new();
    for row in graph::render(graph, &around, loader, batch) {
        if let Some(heading) = row.heading {
            text.push_str(&heading);
            text.push('\n');
        }
        text.push_str(&row.text);
        text.push('\n');
    }
    text.push('\n');
    text
}

// How a file's lines are prefixed, if at all.
enum Numbers<'a> {
    // No numbers: a session without `splice`.
    None,
    // A file no language sorts, under `splice`: every line carries one.
    All,
    // A sorted file under `splice`: only the key lines do.
    Table(&'a Table),
}

impl Numbers<'_> {
    // Do any lines carry a number? A gutter is only reserved when they do.
    fn on(&self) -> bool {
        !matches!(self, Numbers::None)
    }

    fn numbered(&self, at: usize) -> bool {
        match self {
            Numbers::None => false,
            Numbers::All => true,
            Numbers::Table(table) => table.key(at.saturating_sub(1)),
        }
    }
}

// A body and, when the file continues past it, the line that says so.
struct Body {
    text: String,

    // The file line this window reaches last, 1-based: what a stain filter reads.
    last: usize,
    status: Option<String>,
}

// The window's lines, prefixed by a gutter as wide as the file's own numbers, capped by bytes. The gutter is `total`'s digit count plus one pipe, so a numbered line and an unnumbered one start in the same column and an empty line costs a newline and nothing else.
fn assemble<'a>(
    first: usize,
    total: usize,
    limit: usize,
    lines: impl Iterator<Item = Option<&'a str>>,
    numbers: &Numbers<'_>,
    max_bytes: usize,
) -> Body {
    let width = skeleton::width(total);
    let mut text = String::new();
    let mut bytes = 0usize;
    let mut shown = 0usize;
    let mut by_bytes = false;
    // The file line this window reaches last: a fold spends lines without drawing them, and the next start counts the file, not the page.
    let mut last = first.saturating_sub(1);
    // A skeleton keeps most lines out: they take no room and only advance the file line, so only a window's own text ever reaches the mask.
    let drawn: Vec<Option<&'a str>> = lines.collect();
    let filled: Vec<&str> = drawn.iter().map(|line| line.unwrap_or("")).collect();
    let masked = mask::block(&filled);
    for (index, held) in masked.into_iter().enumerate() {
        if shown >= limit {
            break;
        }
        let at = first + index;
        let mask::Shown::Line(line) = held else {
            // A folded run draws its own first line and spends the rest: the numbers it skips are the point, and they lie behind the window all the same.
            last = at;
            continue;
        };
        // The skeleton kept this line out: it draws nothing and takes no room.
        if drawn[index].is_none() {
            last = at;
            continue;
        }
        let line = line.as_ref();
        let blank = line.trim().is_empty();
        let number = numbers.numbered(at);
        let gutter = if blank || !numbers.on() { 0 } else { width + 1 };
        let room = max_bytes.saturating_sub(bytes + gutter);
        if line.len() + 1 > room {
            // The line is longer than the bytes left: keep what fits, and let the next read start at it again so no character is lost.
            let keep = floor_boundary(line, room.saturating_sub(1));
            if keep > 0 {
                push(&mut text, at, &line[..keep], number, numbers.on(), width);
                by_bytes = true;
            }
            break;
        }
        push(&mut text, at, line, number, numbers.on(), width);
        bytes += gutter + line.len() + 1;
        shown += 1;
        last = at;
    }
    let status = (last < total).then(|| {
        let cap = if by_bytes {
            format!("{} KiB cap; ", max_bytes / 1024)
        } else {
            String::new()
        };
        format!("[{cap}{last} of {total} lines; next start {}]", last + 1)
    });
    Body { text, last, status }
}

// One line: its number, or the same width of blanks, then the pipe that ends the gutter.
fn push(out: &mut String, at: usize, line: &str, number: bool, on: bool, width: usize) {
    if !on {
        // Without numbers the body is the file itself, so a line of spaces stays a line of spaces.
        out.push_str(line);
        out.push('\n');
        return;
    }
    if line.trim().is_empty() {
        out.push('\n');
        return;
    }
    let mark = number.then_some(at);
    out.push_str(&skeleton::numbered(width, mark, line));
    out.push('\n');
}

struct Streamed {
    total: usize,
    // The window's lines, unprefixed: the gutter needs the total, which is only known at the end.
    lines: Vec<String>,
}

// A file of any other kind, streamed line by line so a huge one never lands in memory whole.
// Blocking: the whole file is read here, capped at MAX_STREAM_BYTES.
fn streamed(
    path: &Path,
    offset: usize,
    limit: usize,
    max_bytes: usize,
    stop: &Stop,
) -> Result<Streamed> {
    use std::io::BufRead as _;

    let meta = std::fs::metadata(path).context("failed to read file size")?;
    anyhow::ensure!(
        meta.len() <= MAX_STREAM_BYTES,
        "the file is {} MiB; `read` refuses files above {} MiB",
        meta.len().div_ceil(1024 * 1024),
        MAX_STREAM_BYTES / (1024 * 1024),
    );
    let file = std::fs::File::open(path).context("failed to open file")?;
    let mut reader = std::io::BufReader::new(file);
    let mut buf: Vec<u8> = Vec::new();
    let mut lines: Vec<String> = Vec::new();
    let mut kept = 0usize;
    let mut total = 0usize;
    loop {
        buf.clear();
        if stop.is_stopped() {
            break;
        }
        if reader.read_until(b'\n', &mut buf)? == 0 {
            break;
        }
        total += 1;
        if total < offset || lines.len() >= limit || kept >= max_bytes {
            continue;
        }
        let line = std::str::from_utf8(&buf).map_err(|_| anyhow!("not a valid UTF-8 text file"))?;
        let line = line.trim_end_matches(['\n', '\r']);
        kept += line.len() + 1;
        lines.push(line.to_string());
    }
    Ok(Streamed { total, lines })
}

// The largest character boundary within the first `bytes` bytes.
fn floor_boundary(line: &str, bytes: usize) -> usize {
    let mut end = bytes.min(line.len());
    while end > 0 && !line.is_char_boundary(end) {
        end -= 1;
    }
    end
}

// One line for a history listing: the paths, the first named and the rest counted.
fn summary(call: &CallRecord) -> String {
    let paths = summary::paths(call, "files");
    let first = paths.first().cloned().unwrap_or_default();
    summary::counted(&first, paths.len())
}
