// The language's parser as one pass over the merged text. It answers whether the text parses, and which written block is at fault when it does not; it never lays the text out, so what lands is exactly what the batch spliced.

use std::path::Path;
use std::sync::Arc;

use super::edit::{self, Edit};

use crate::platform::stop::Stop;
use crate::server::agent::tools::fs::lang::Parser;
use crate::server::agent::tools::fs::lang::verdict::Outcome;

// What the parser made of one merged change.
pub(crate) struct Settled {
    // The edits whose block the parser blames on its own, with its words. Positions into the edits handed over.
    pub blamed: Vec<(usize, String)>,

    // What the parser said about a path it never read; it blames no block for it.
    pub skipped: Option<String>,
}

// Every edit spliced into the snapshot once, handed to the language as one text. A text the parser accepts leaves nothing to blame; a text it refuses is tried block by block, to say which one it blames. `None` = the turn was stopped, so nothing is written.
pub(crate) fn settle(
    base: &str,
    edits: &[Edit],
    parser: Parser,
    path: &Path,
    stop: &Arc<Stop>,
) -> Option<Settled> {
    let drafted = raw(base, edits);
    match parser(&drafted, path, stop) {
        Outcome::Parsed => Some(Settled {
            blamed: Vec::new(),
            skipped: None,
        }),
        // A path the parser never read carries no blame and one word of its own.
        Outcome::Skipped(why) => Some(Settled {
            blamed: Vec::new(),
            skipped: Some(why),
        }),
        Outcome::Stopped => None,
        Outcome::Unparsed(why) => {
            let blamed = match edits.len() {
                // One edit is the whole text: the parser has already named it.
                1 => vec![(0, why.message.clone())],
                _ => blame(base, edits, parser, path, stop)?,
            };
            Some(Settled {
                blamed,
                skipped: None,
            })
        }
    }
}

// The snapshot with every change in place: what is written, always.
fn raw(base: &str, edits: &[Edit]) -> String {
    let refs: Vec<&Edit> = edits.iter().collect();
    edit::spliced(base, &refs)
}

// Which blocks do not parse on their own, one trial each: the report a refusal of the whole text cannot give by itself.
fn blame(
    base: &str,
    edits: &[Edit],
    parser: Parser,
    path: &Path,
    stop: &Arc<Stop>,
) -> Option<Vec<(usize, String)>> {
    let mut out = Vec::new();
    for (at, change) in edits.iter().enumerate() {
        let picked = std::slice::from_ref(change);
        let drafted = raw(base, picked);
        match parser(&drafted, path, stop) {
            Outcome::Unparsed(why) => out.push((at, why.message)),
            Outcome::Stopped => return None,
            Outcome::Parsed | Outcome::Skipped(_) => {}
        }
    }
    Some(out)
}
