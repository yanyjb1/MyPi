// The `search` tool: one source, one query, results merged.

use anyhow::Result;

use super::super::contract::env::Env;
use super::super::contract::output::ToolOutput;
use super::super::contract::view::CallRecord;
use super::super::spec::{Args, Kind, Param, Tool, ToolProgress};
use super::super::summary;
use super::{image, text};

const QUERY: usize = 0;
const PROVIDER: usize = 1;
const LIMIT: usize = 2;

const ACCEPTED: usize = image::NAMES.len() + text::NAMES.len();

// Every name the one `provider` field accepts: the image sources, then the text sources beside them.
const PROVIDERS: &[&str] = &joined::<ACCEPTED>([image::NAMES, text::NAMES]);

const fn joined<const N: usize>(parts: [&[&'static str]; 2]) -> [&'static str; N] {
    let mut out = [""; N];
    let mut at = 0;
    let mut part = 0;
    while part < parts.len() {
        let mut i = 0;
        while i < parts[part].len() {
            out[at] = parts[part][i];
            at += 1;
            i += 1;
        }
        part += 1;
    }
    out
}

// The names themselves live in the `search-sources` skill, so this line only says which shape answers what.
const PROVIDER_ABOUT: &str = "The one source this query runs against, by its exact name: an `HTTP:` \
     name (one plain request, `limit` results) or an `IMAGE:` name (captioned pictures). Read the \
     `search-sources` skill for the full list and what each one is good for.";

const QUERY_ARG: Param = Param::req(
    "query",
    Kind::Text,
    "The search words, passed through verbatim.",
);
const PROVIDER_ARG: Param = Param::req("provider", Kind::Choice(PROVIDERS), PROVIDER_ABOUT);
const LIMIT_ARG: Param = Param::df(
    "limit",
    Kind::Number,
    "How many results to return: pictures from an image source, entries from an HTTP text source.",
    "8",
);

const PARAMS: &[Param] = &[QUERY_ARG, PROVIDER_ARG, LIMIT_ARG];

const ABOUT: &str = "Search one source over plain HTTP for titled links, or one image source for \
     captioned pictures, each with its file and the page it sits on.";
const FIELDS: &str = "An HTTP: source returns up to `limit` titled links; an IMAGE: source returns \
     up to `limit` captioned pictures, each with its file and source page.";

pub(crate) const TOOL: Tool = Tool {
    name: "search",
    about: ABOUT,
    fields: FIELDS,
    params: PARAMS,
    run,
    summary,
};

fn run(env: &mut Env, args: &Args, _progress: &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput> {
    let query = args.str(QUERY)?;
    let provider = args.choice(PROVIDER)?;
    let limit = args.int(LIMIT)?;
    anyhow::ensure!(
        (1..=100).contains(&limit),
        "`limit` must be between 1 and 100"
    );
    let text = if provider.starts_with("IMAGE:") {
        image::run(env, &query, &provider, limit as usize)?
    } else {
        text::run(env, &query, &provider, limit as usize)?
    };
    Ok(ToolOutput::text(text))
}

// One line for a history listing: the query.
fn summary(call: &CallRecord) -> String {
    summary::flat(&summary::field(call, "query").unwrap_or_default())
}
