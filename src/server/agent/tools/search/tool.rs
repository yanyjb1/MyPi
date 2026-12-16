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
#[cfg(feature = "browser")]
const PAGES: usize = 3;

// The text engines exist only in a browser build, so each build contributes its own names.
#[cfg(feature = "browser")]
const ENGINES: &[&str] = crate::browser::ENGINES;
#[cfg(not(feature = "browser"))]
const ENGINES: &[&str] = &[];

// The image source only a browser build carries, kept apart so no build offers what it cannot answer.
#[cfg(feature = "browser")]
const BROWSER_IMAGE: &[&str] = &[image::BING];
#[cfg(not(feature = "browser"))]
const BROWSER_IMAGE: &[&str] = &[];

const ACCEPTED: usize =
    ENGINES.len() + image::NAMES.len() + text::NAMES.len() + BROWSER_IMAGE.len();

// Every name the one `provider` field accepts: the browser engines, then the open sources beside them.
const PROVIDERS: &[&str] = &joined::<ACCEPTED>([ENGINES, image::NAMES, text::NAMES, BROWSER_IMAGE]);

const fn joined<const N: usize>(parts: [&[&'static str]; 4]) -> [&'static str; N] {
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
const PROVIDER_ABOUT: &str = "The one source this query runs against, by its exact name: an engine \
     name (a browser walk), an `HTTP:` name (one plain request, `limit` results), or an `IMAGE:` name \
     (captioned pictures). Read the `search-sources` skill for the full list and what each one is good \
     for.";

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
#[cfg(feature = "browser")]
const PAGES_ARG: Param = Param::df(
    "pages",
    Kind::Number,
    "For a text engine: how many result pages to merge, starting at 1.",
    "1",
);

#[cfg(feature = "browser")]
const PARAMS: &[Param] = &[QUERY_ARG, PROVIDER_ARG, LIMIT_ARG, PAGES_ARG];
#[cfg(not(feature = "browser"))]
const PARAMS: &[Param] = &[QUERY_ARG, PROVIDER_ARG, LIMIT_ARG];

#[cfg(feature = "browser")]
const ABOUT: &str = "Search the web through one engine and merge pages 1..N, or ask one source over \
     plain HTTP, or search one image source for captioned pictures. The pages themselves are \
     `browser read`.";
#[cfg(not(feature = "browser"))]
const ABOUT: &str = "Search one source over plain HTTP for titled links, or one image source for \
     captioned pictures, each with its file and the page it sits on.";

#[cfg(feature = "browser")]
const FIELDS: &str = "An engine (google|bing|baidu) merges up to `pages` result pages; an HTTP: \
     source returns up to `limit` titled links; an IMAGE: source returns up to `limit` captioned \
     pictures, each with its file and source page.";
#[cfg(not(feature = "browser"))]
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
    if provider.starts_with("IMAGE:") || provider.starts_with("HTTP:") {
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
        return Ok(ToolOutput::text(text));
    }
    #[cfg(feature = "browser")]
    {
        let pages = args.int(PAGES)?;
        anyhow::ensure!(
            (1..=u32::MAX as i64).contains(&pages),
            "`pages` must be at least 1"
        );
        let a = crate::browser::WebArgs {
            op: "search".to_string(),
            url: None,
            raw: false,
            operable: false,
            query: Some(query),
            provider: Some(provider),
            pages: pages as u32,
            selector: None,
            value: None,
            full_page: false,
            main: false,
        };
        let text = crate::browser::run(
            &env.defaults.browser,
            &a,
            env.session,
            &env.defaults.rules,
            &env.stop,
        )?;
        Ok(ToolOutput::text(text))
    }
    #[cfg(not(feature = "browser"))]
    {
        anyhow::bail!("`{provider}` is not a source in this build; give an HTTP: or IMAGE: source")
    }
}

// One line for a history listing: the query.
fn summary(call: &CallRecord) -> String {
    summary::flat(&summary::field(call, "query").unwrap_or_default())
}
