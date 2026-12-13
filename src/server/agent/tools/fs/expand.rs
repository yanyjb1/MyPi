// Macro expansion: `@@COPY(path:a..b)@@` copies a snapshot's lines in, `@@CUT(path:a..b)@@` moves them out of where they stand.

// Where a macro's written path lands among the batch's snapshots.
pub(crate) enum Find {
    // A snapshot this batch holds, by its index in the batch's file table.
    File(usize),
    // The path names nothing: no such file, or one this conversation never read.
    Missing(String),
}

// The batch's snapshots, as a macro reads them: one row per file it may name.
pub(crate) trait Library {
    // One snapshot's lines, in file order.
    fn lines(&self, file: usize) -> &[String];

    // Where a macro's written path lands.
    fn find(&self, raw: &str) -> Find;
}

// One cut macro: the lines of one file, 1-based inclusive, moving out of it.
#[derive(Debug, Clone)]
pub(crate) struct Cut {
    // The file the lines leave; the file the macro stands in counts too, and leaving it there is the caller's own edit.
    pub(crate) file: usize,
    pub(crate) first: usize,
    pub(crate) last: usize,
}

// One `new` with its macros filled in, and the cuts it asked for.
pub(crate) struct Piece {
    // The text with every macro replaced by the lines it names.
    pub(crate) text: String,

    // Every cut macro, in the order it was written.
    pub(crate) cuts: Vec<Cut>,

    // The first macro that named nothing this batch can read, in its own words: the item it belongs to writes nothing.
    pub(crate) error: Option<String>,
}

// Fill every macro in `new`, reading snapshots through `library`. `own` is the file the text belongs to; a macro of no path names it, and a whole-file write passes `None`, where such a macro stands as the text it was written as.
pub(crate) fn expand(new: &str, own: Option<usize>, library: &dyn Library) -> Piece {
    let mut text = String::with_capacity(new.len());
    let mut cuts: Vec<Cut> = Vec::new();
    let mut error: Option<String> = None;
    let mut at = 0usize;
    while let Some(found) = new[at..].find(MARKS) {
        let from = at + found;
        let wider = from + MARKS.len();
        let Some(mark) = mark(&new[from..]) else {
            text.push_str(&new[at..wider]);
            at = wider;
            continue;
        };
        let written = &new[from..from + mark.width];
        let file = match mark.path.as_deref() {
            None => own,
            Some(raw) => match library.find(raw) {
                Find::File(file) => Some(file),
                Find::Missing(why) => {
                    error.get_or_insert(why);
                    None
                }
            },
        };
        let Some(file) = file else {
            text.push_str(&new[at..from + mark.width]);
            at = from + mark.width;
            continue;
        };
        let held = library.lines(file);
        if mark.first < 1 || mark.last < mark.first || mark.last > held.len() {
            error.get_or_insert_with(|| {
                format!(
                    "`{written}` names lines {first}..{last} of a file holding {total}",
                    first = mark.first,
                    last = mark.last,
                    total = held.len()
                )
            });
            text.push_str(&new[at..from + mark.width]);
        } else {
            text.push_str(&new[at..from]);
            text.push_str(&held[mark.first - 1..mark.last].join("\n"));
            if mark.cut {
                cuts.push(Cut {
                    file,
                    first: mark.first,
                    last: mark.last,
                });
            }
        }
        at = from + mark.width;
    }
    text.push_str(&new[at..]);
    Piece {
        text,
        cuts,
        error,
    }
}

// Every path a text's macros name, so the batch can take their snapshots before it expands anything.
pub(crate) fn paths(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut at = 0usize;
    while let Some(found) = text[at..].find(MARKS) {
        let from = at + found;
        let Some(mark) = mark(&text[from..]) else {
            at = from + MARKS.len();
            continue;
        };
        if let Some(path) = mark.path
            && !out.contains(&path)
        {
            out.push(path);
        }
        at = from + mark.width;
    }
    out
}

// One macro's shape, before its range is checked against the snapshot it names.
struct Mark {
    // The path the macro wrote, trimmed; `None` names the file the macro stands in.
    path: Option<String>,
    cut: bool,
    first: usize,
    last: usize,
    // How many bytes the macro takes in the text.
    width: usize,
}

// The macro at the head of `rest`, if the marks there spell one.
fn mark(rest: &str) -> Option<Mark> {
    let (cut, head, body) = match rest.strip_prefix(COPY) {
        Some(body) => (false, COPY, body),
        None => (true, CUT, rest.strip_prefix(CUT)?),
    };
    let closing = body.find(END)?;
    let inner = &body[..closing];
    // The range is the one `from..to` at the end; a path keeps every dot and colon before it, so a Windows drive survives.
    let (path, range) = match inner.rsplit_once("..") {
        Some((head, _)) => match head.rfind(':') {
            Some(colon) => (Some(head[..colon].trim().to_string()), &inner[colon + 1..]),
            None => (None, inner),
        },
        None => return None,
    };
    let (first, last) = range.split_once("..")?;
    let first = first.trim().parse::<usize>().ok()?;
    let last = last.trim().parse::<usize>().ok()?;
    Some(Mark {
        path,
        cut,
        first,
        last,
        width: head.len() + closing + END.len(),
    })
}

// The two marks that open and close a macro.
const MARKS: &str = concat!("@", "@");

// A macro's own words, each mark written apart so no source line reads as one.
const COPY: &str = concat!("@", "@COPY(");
const CUT: &str = concat!("@", "@CUT(");
const END: &str = concat!(")", "@", "@");
