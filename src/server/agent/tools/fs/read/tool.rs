// The `read` tool: files by line numbers, `:!skeleton` outlines, `:!item` blocks, and directories by name.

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
use crate::server::agent::tools::contract::call::INTERRUPTED;
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::contract::view::CallRecord;
use crate::server::agent::tools::fs::lang::graph::{self, Loader, Scope, Subject};
use crate::server::agent::tools::fs::lang::{self, Table};
use crate::server::agent::tools::fs::license::License;
use crate::server::agent::tools::fs::skeleton::{self, mask, sniff};
use crate::server::agent::tools::fs::splice::TOOL as SPLICE;
use crate::server::agent::tools::spec::{Args, Item, Kind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;

const FILES: usize = 0;

// A source file's own budget: 800 lines, 256 KiB.
const MAX_LINES_SOURCE: usize = 800;
const MAX_BYTES_SOURCE: usize = 256 * 1024;

// Every other file's budget: 200 lines, 64 KiB.
const MAX_LINES: usize = 200;
const MAX_BYTES: usize = 64 * 1024;

// An image's outbound byte cap after optional compression.
const MAX_IMAGE_BYTES: u64 = 4 * 1024 * 1024;
#[cfg(feature = "image")]
const MAX_RAW_IMAGE_BYTES: u64 = 32 * 1024 * 1024;
#[cfg(not(feature = "image"))]
const MAX_RAW_IMAGE_BYTES: u64 = MAX_IMAGE_BYTES;

// A file past this size is refused rather than streamed: one line of it could still fill memory.
const MAX_STREAM_BYTES: u64 = 16 * 1024 * 1024;

const FILE_FIELDS: &[Param] = &[
    Param::req(
        "path",
        Kind::Text,
        "File or directory path. Append `:!skeleton` for a structural outline with line numbers, or `:!item` (with `start` set to the block header) to read a full block by name.",
    ),
    Param::new(
        "start",
        Kind::Axis,
        "1-based line number (default 1) for window reads, or block header string (e.g. `pub fn open`) when `path` ends with `:!item`.",
    ),
    Param::new(
        "limit",
        Kind::Number,
        "Max lines in window mode (capped at 800 for source/config, 200 for Markdown/text).",
    ),
];

const PARAMS: &[Param] = &[Param::req(
    "files",
    Kind::Objects(FILE_FIELDS),
    "Batch of read targets (`[{path, start?, limit?}, ...]`). Failures are isolated per entry.",
)];

pub(crate) const TOOL: Tool = Tool {
    name: "read",
    about: "Batch reader for files and directories; grants edit/delete authorization for every file read. Supports `:!skeleton` outlines, `:!item` block extraction, and module dependency maps.",
    fields: "Each entry opens with `==> <path>`.\n\
             - `:!skeleton`: structural outline with 1-based line numbers (supported source/config/Markdown files).\n\
             - `:!item`: set `start` to a block header from `:!skeleton` or `grep` to read every matching block whole with line numbers.\n\
             - Window mode: 800 lines / 256 KiB for source/config (key lines numbered, module exports/deps/callers appended once per module); 200 lines / 64 KiB for Markdown/plain text; images are auto-compressed within 1568px / 800 KiB when vision is enabled.\n\
             - Directory mode: lists immediate children plus one level into the source tree (collapses 10+ file folders).",
    params: PARAMS,
    run,
    summary,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    let entries = args.objects(FILES)?;
    anyhow::ensure!(!entries.is_empty(), "`files` must name at least one path");

    let total = entries.len();
    let targets: Vec<Result<Said>> = entries.iter().map(|entry| said(env, entry)).collect();
    let batch: BTreeSet<PathBuf> = targets
        .iter()
        .filter_map(|one| one.as_ref().ok().map(|held| held.path.clone()))
        .collect();

    let mut out = String::new();
    let mut outcomes: Vec<ItemOk> = Vec::with_capacity(total);
    let mut failed = 0usize;
    let mut images: Vec<ImagePart> = Vec::new();
    let mut stained: Vec<Value> = Vec::new();

    for (entry, target) in entries.iter().zip(targets) {
        if env.stop.is_stopped() {
            break;
        }
        let result = match target {
            Ok(held) => match &held.mode {
                Mode::Item(wanted) => {
                    named(env, &batch, &held.path, &held.shown, wanted, &mut stained)
                }
                Mode::Window => block(env, &batch, entry, &held, false, &mut stained),
                Mode::Skeleton => block(env, &batch, entry, &held, true, &mut stained),
            },
            Err(e) => Err(e),
        };
        match result {
            Ok((text, attached)) => {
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
                failed += 1;
                let path = entry.text("path").unwrap_or_else(|_| entry.label());
                if !out.is_empty() {
                    out.push('\n');
                }
                let _ = write!(out, "{}[error: {e:#}]", header(&path));
                outcomes.push(ItemOk::failed(format!("{e:#}")));
            }
        }
    }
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

enum Mode {
    Window,
    Item(String),
    Skeleton,
}

struct Said {
    path: PathBuf,
    shown: String,
    mode: Mode,
}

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

fn way(raw: &str, item: &Item) -> Result<(String, Mode)> {
    let Some(at) = raw.rfind(":!") else {
        return Ok((raw.to_string(), Mode::Window));
    };
    let (named, suffix) = raw.split_at(at);
    let mode = match &suffix[2..] {
        "item" => {
            let wanted = item.opt_str("start")?.ok_or_else(|| {
                anyhow!(
                    "`{}.start` is required for `:!item` (pass a block header)",
                    item.label()
                )
            })?;
            Mode::Item(wanted)
        }
        "skeleton" => Mode::Skeleton,
        other => bail!(
            "`{}` ends in `:!{other}`, which names no mode: a path takes `:!item` or `:!skeleton`",
            item.label()
        ),
    };
    Ok((named.to_string(), mode))
}

fn start(item: &Item) -> Result<usize> {
    let at = match item.opt_any("start")? {
        None => 1,
        Some(Value::Number(n)) => match n.as_i64() {
            Some(v) if v >= 1 => v as usize,
            _ => bail!("`{}.start` is 1-based", item.label()),
        },
        Some(Value::String(raw)) => raw.trim().parse::<usize>().map_err(|_| {
            anyhow!(
                "`{}.start` must be a line number; only `:!item` takes a block header",
                item.label()
            )
        })?,
        Some(_) => bail!(
            "`{}.start` must be a line number; only `:!item` takes a block header",
            item.label()
        ),
    };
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
    stained.extend(spans);
    text.push_str(&answer);
    Ok((text, Vec::new()))
}

pub(super) fn header(raw: &str) -> String {
    format!("==> {raw}\n")
}

fn titled(raw: &str, text: &str) -> String {
    format!("{}{text}", header(raw))
}

fn image(env: &Env, path: &Path) -> Result<Option<(ImagePart, Option<String>)>> {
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
        meta.len() <= MAX_RAW_IMAGE_BYTES,
        "the image is {} KiB; the cap is {} KiB",
        meta.len().div_ceil(1024),
        MAX_RAW_IMAGE_BYTES / 1024,
    );
    let raw = std::fs::read(path).context("failed to read image")?;
    let prepared = crate::platform::image::prepare(raw, format);
    anyhow::ensure!(
        prepared.bytes.len() as u64 <= MAX_IMAGE_BYTES,
        "the image is {} KiB after compression; the cap is {} KiB",
        prepared.bytes.len().div_ceil(1024),
        MAX_IMAGE_BYTES / 1024,
    );
    let note = prepared.note();
    let data = crate::platform::base64::encode(&prepared.bytes);
    Ok(Some((
        ImagePart {
            format: prepared.format,
            data,
        },
        note,
    )))
}

fn window(item: &Item, cap: usize) -> Result<usize> {
    match item.opt_int("limit")? {
        None => Ok(cap),
        Some(n) => {
            anyhow::ensure!(n >= 1, "`{}.limit` must be at least 1", item.label());
            Ok((n as usize).min(cap))
        }
    }
}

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
    if env.run.lang.is_dir(path) {
        anyhow::ensure!(
            !key_only,
            "`:!skeleton` only applies to a single file; omit `:!skeleton` to list the directory"
        );
        let (counts, body) = dir::listing(
            path,
            &env.workspace.cwd(),
            &env.defaults.persistent_docs,
            &env.run.lang,
        )?;
        return Ok((titled(&format!("{raw}  {counts}"), &body), Vec::new()));
    }

    if let Some((image, note)) = image(env, path)? {
        let text = match note {
            Some(note) => titled(raw, &format!("{note}\n")),
            None => String::new(),
        };
        return Ok((text, vec![image]));
    }

    let splice = env.allows(SPLICE.name);
    let language = lang::owner(path);
    let source = language.is_some_and(|one| one.source);
    let limit = window(item, if source { MAX_LINES_SOURCE } else { MAX_LINES })?;
    let max_bytes = if source { MAX_BYTES_SOURCE } else { MAX_BYTES };
    let whole = if language.is_some() {
        env.run.lang.read(path)
    } else {
        None
    };

    let mut streamed_license = None;
    let body = match &whole {
        Some(text) => {
            let lines: Vec<&str> = text.lines().collect();
            let total = lines.len();
            anyhow::ensure!(
                offset <= total || (total == 0 && offset == 1),
                "`{}.start` ({offset}) is past end of file ({total} lines)",
                item.label()
            );
            let table = env.run.lang.table(path, text);
            let drawn: Vec<Option<&str>> = if key_only {
                (0..total)
                    .map(|at| table.in_skeleton(at).then(|| lines[at]))
                    .collect()
            } else {
                lines.iter().copied().map(Some).collect()
            };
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
            anyhow::ensure!(
                offset <= streamed.total || (streamed.total == 0 && offset == 1),
                "`{}.start` ({offset}) is past end of file ({} lines)",
                item.label(),
                streamed.total
            );
            streamed_license = streamed.license;
            let numbers = if splice { Numbers::All } else { Numbers::None };
            let lines = streamed.lines.iter().map(|line| Some(line.as_str()));
            assemble(offset, streamed.total, limit, lines, &numbers, max_bytes)
        }
    };

    if let Some(text) = &whole {
        env.seen.stamp(path.to_path_buf(), text);
    } else if let Some(license) = streamed_license {
        env.seen.stamp_license(path.to_path_buf(), license);
    }

    let mut text = body.text;

    if !key_only
        && let Some(graph) = lang::module_graph(path)
        && let Some(whole) = &whole
        && let Some(unit) = graph::unit(graph, &env.run.lang, path)
    {
        let subject = Subject {
            file: path,
            text: Arc::clone(whole),
            scope: Scope::Whole,
        };
        let is_entry = unit.entry.as_deref() == Some(path);
        if is_entry || env.seen.dirs.insert(unit.place.clone()) {
            text.push_str(&sketch(graph, &env.run.lang, &subject, batch));
            env.seen.dirs.insert(unit.place);
        }
    }

    if let Some(status) = &body.status {
        text.push_str(status);
        text.push('\n');
    }

    if let Some(whole) = &whole
        && let Some(one) =
            skeleton::stains_entry(path, whole, |line| line >= offset && line <= body.last)
    {
        stained.push(one);
    }
    Ok((titled(raw, &text), Vec::new()))
}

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

enum Numbers<'a> {
    None,
    All,
    Table(&'a Table),
}

impl Numbers<'_> {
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

struct Body {
    text: String,
    last: usize,
    status: Option<String>,
}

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
    let mut last = first.saturating_sub(1);
    let drawn: Vec<Option<&'a str>> = lines.collect();
    let filled: Vec<&str> = drawn.iter().map(|line| line.unwrap_or("")).collect();
    let masked = mask::block(&filled);
    for (index, held) in masked.into_iter().enumerate() {
        if shown >= limit {
            break;
        }
        let at = first + index;
        let mask::Shown::Line(line) = held else {
            last = at;
            continue;
        };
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
            let keep = line.floor_char_boundary(room.saturating_sub(1));
            if keep > 0 {
                skeleton::push_line(&mut text, at, &line[..keep], number, numbers.on(), width);
                by_bytes = true;
            }
            break;
        }
        skeleton::push_line(&mut text, at, line, number, numbers.on(), width);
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

struct Streamed {
    total: usize,
    lines: Vec<String>,
    license: Option<License>,
}

fn streamed(
    path: &Path,
    offset: usize,
    limit: usize,
    max_bytes: usize,
    stop: &Stop,
) -> Result<Streamed> {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::Hasher as _;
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
    let mut hasher = DefaultHasher::new();
    let mut kept = 0usize;
    let mut total = 0usize;
    let mut stopped = false;
    loop {
        buf.clear();
        if stop.is_stopped() {
            stopped = true;
            break;
        }
        if reader.read_until(b'\n', &mut buf)? == 0 {
            break;
        }
        let line = std::str::from_utf8(&buf).map_err(|_| anyhow!("not a valid UTF-8 text file"))?;
        hasher.write(&buf);
        total += 1;
        if total < offset || lines.len() >= limit || kept >= max_bytes {
            continue;
        }
        let line = line.trim_end_matches(['\n', '\r']);
        kept += line.len() + 1;
        lines.push(line.to_string());
    }
    Ok(Streamed {
        total,
        lines,
        license: (!stopped).then(|| License::from_hash(hasher.finish())),
    })
}

fn summary(call: &CallRecord) -> String {
    let paths = summary::paths(call, "files");
    let first = paths.first().cloned().unwrap_or_default();
    summary::counted(&first, paths.len())
}
