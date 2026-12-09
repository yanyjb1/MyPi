// The `grep` tool: hits inside the source tree a call stands in, each with the piece around it.

use super::{render, scan};
use crate::server::agent::tools::contract::env::Env;
use crate::server::agent::tools::contract::output::ToolOutput;
use crate::server::agent::tools::contract::view::CallRecord;
use crate::server::agent::tools::spec::{Args, Kind, Param, Tool, ToolProgress};
use crate::server::agent::tools::summary;
use anyhow::Result;

const QUERY: usize = 0;
const REGEX: usize = 1;
const SCOPE: usize = 2;
const LAVISH: usize = 3;

const PARAMS: &[Param] = &[
    Param::new(
        "query",
        Kind::Text,
        "Exact literal text match by default; pass `regex: true` to use regular expression syntax (`|`, `.*`, `\\s`), or use a relation query (`A::b`, `A.b`, `#id`, `.class`, `Class.method`, or symbol name).",
    ),
    Param::df(
        "regex",
        Kind::Flag,
        "Set to `true` when `query` uses regular expression syntax (default: `false`, exact literal match).",
        "false",
    ),
    Param::new(
        "scope",
        Kind::TextList,
        "Optional paths inside the session's source tree, or under a top-level directory of the temp dir: a directory, a file a sorter claims, or a pattern over a directory's remaining segments (`*` within one, `?` one character, `[...]` a set, `**` across several). A pattern with no directory before it starts at the session's directory. Omitted, the session's tree alone.",
    ),
    Param::df(
        "lavish",
        Kind::Flag,
        "Raise output detail by one tier to reduce folding.",
        "false",
    ),
];

pub(crate) const TOOL: Tool = Tool {
    name: "grep",
    about: "Part of the FS family (`read`, `grep`, `splice`/`edit`, `write`). Structural and text search across indexed source, config, and document trees in the workspace. Returns exact 1-based hit line numbers inside enclosing item hierarchies and authorizes displayed files for editing.",
    fields: "- Scope & capability: Searches programming/script sources, structured configs/data, and structured documents (e.g. Markdown) inside detected project/document trees. Unindexed files (such as root configs outside a tree, `.txt`, `.log`, or unsupported formats) are skipped—use `read` for those.\n\
             - Relation queries: For languages with symbol indexing, `query` also triggers cross-file symbol/declaration lookup (`A::b`, `A.b`, `#id`, `.class`, `Class.method`, or bare symbol name).\n\
             - Output & tiers: Header reports hit/item/file counts, density tier (`1`-`3`), and active `scope` paths. Tier 3 prints each matched file's item count along with its hit lines and enclosing item header lines (for open/close blocks) within a 500-row budget. If the footer reports `DOWNSHIFTED` (tier 2 or 3), pass `lavish: true` for denser output, narrow `scope`, or use `read` with `:!item` on any item header you care about. When tier 3 exceeds its row budget, omitted file counts appear as `[+N more files]` at the bottom.\n\
             - Follow-up reading: To inspect the full line-numbered source of a folded item, call `read` with `path: \"<file>:!item\"` and `start` set to that item's header.",
    params: PARAMS,
    run,
    summary,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    let query = args.str(QUERY)?;
    anyhow::ensure!(!query.is_empty(), "`query` is empty");
    let regex = args.flag(REGEX)?;
    let lavish = args.flag(LAVISH)?;
    let mut scope = args.str_list(SCOPE)?;
    let zone = scan::zone(&env.workspace.cwd(), &scope, &env.lang);
    let matcher = if regex {
        scan::Matcher::pattern(&query)?
    } else {
        scan::Matcher::text(&query)
    };
    let scope = scan::roots(&zone, &mut scope, &env.lang);
    let files = scan::collect(&scope.picked, &matcher, &env.lang);
    let mode = if regex { "regex" } else { "literal" };
    let (text, shown, stains) = render::answer(
        &query, mode, &files, &zone, &env.lang, env.grep, lavish, &scope,
    );
    render::stamp(&mut env.seen, &files, &shown);
    let mut produced = ToolOutput::text(text);
    if stains.as_array().is_some_and(|rows| !rows.is_empty()) {
        produced.memo = Some(serde_json::json!({ "spans": stains }));
    }
    Ok(produced)
}

// One line for a history listing: the query.
fn summary(call: &CallRecord) -> String {
    summary::flat(&summary::field(call, "query").unwrap_or_default())
}
