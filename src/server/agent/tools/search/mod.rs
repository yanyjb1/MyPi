// The `search` tool: one engine or one image source, one query, results merged.

mod image;

use anyhow::Result;

use super::contract::env::Env;
use super::contract::output::ToolOutput;
use super::contract::view::CallRecord;
use super::spec::{Args, Kind, Param, Tool, ToolProgress};
use super::summary;

const QUERY: usize = 0;
const PROVIDER: usize = 1;
#[cfg(feature = "browser")]
const PAGES: usize = 2;
const LIMIT: usize = 3;

// Every name the one `provider` field accepts, by what was built: the text engines and Bing's image source only with the browser, the open image sources always.
const PROVIDERS: &[&str] = &[
    #[cfg(feature = "browser")]
    crate::browser::ENGINES[0],
    #[cfg(feature = "browser")]
    crate::browser::ENGINES[1],
    #[cfg(feature = "browser")]
    crate::browser::ENGINES[2],
    image::NAMES[0],
    image::NAMES[1],
    image::NAMES[2],
    image::NAMES[3],
    #[cfg(feature = "browser")]
    image::BING,
];

// The provider's description follows the build, because the text engines exist only with the browser.
#[cfg(feature = "browser")]
const PROVIDER_ABOUT: &str = "The one source this query runs against. Text engines: google, bing, \
     baidu. Image sources, named by their IMAGE: label: IMAGE:wikimedia (broadest, encyclopedic and \
     nature), IMAGE:openverse (openly-licensed photos), IMAGE:nasa (space and earth science), \
     IMAGE:europe_pmc (captioned figures inside biomedical papers), IMAGE:bing (general web image \
     search, widest reach).";
#[cfg(not(feature = "browser"))]
const PROVIDER_ABOUT: &str = "The one image source this query runs against, named by its IMAGE: \
     label: IMAGE:wikimedia (broadest, encyclopedic and nature), IMAGE:openverse (openly-licensed \
     photos), IMAGE:nasa (space and earth science), IMAGE:europe_pmc (captioned figures inside \
     biomedical papers).";

const PARAMS: &[Param] = &[
    Param::new(
        "query",
        Kind::Text,
        "The search words, passed through verbatim.",
    ),
    Param::new("provider", Kind::Choice(PROVIDERS), PROVIDER_ABOUT),
    Param::df(
        "pages",
        Kind::Number,
        "For a text engine: how many result pages to merge, starting at 1.",
        "1",
    ),
    Param::df(
        "limit",
        Kind::Number,
        "For an image source: how many pictures to return.",
        "8",
    ),
];

#[cfg(feature = "browser")]
const ABOUT: &str = "Search the web through one engine and merge pages 1..N, or search one image \
     source for captioned pictures. The pages themselves are `browser read`.";
#[cfg(not(feature = "browser"))]
const ABOUT: &str = "Search one image source for captioned pictures, each with its file and the page \
     it sits on.";

#[cfg(feature = "browser")]
const FIELDS: &str = "query and provider are always needed. A text engine (google|bing|baidu) reads \
     pages to merge with `pages`; an IMAGE: source returns up to `limit` captioned pictures, each with \
     its file and the page it sits on.";
#[cfg(not(feature = "browser"))]
const FIELDS: &str = "query and provider are always needed; provider names an IMAGE: source, which \
     returns up to `limit` captioned pictures, each with its file and the page it sits on.";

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
    if provider.starts_with("IMAGE:") {
        let limit = args.int(LIMIT)?;
        anyhow::ensure!(
            (1..=100).contains(&limit),
            "`limit` must be between 1 and 100"
        );
        let text = image::run(env, &query, &provider, limit as usize)?;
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
            query: Some(query),
            provider: Some(provider),
            pages: pages as u32,
            selector: None,
            value: None,
            full_page: false,
            main: false,
        };
        let text = crate::browser::run(&env.browser, &a, env.session, &env.rules, &env.stop)?;
        return Ok(ToolOutput::text(text));
    }
    #[cfg(not(feature = "browser"))]
    {
        anyhow::bail!("`{provider}` is not a source in this build; give an IMAGE: source")
    }
}

// One line for a history listing: the query.
fn summary(call: &CallRecord) -> String {
    summary::flat(&summary::field(call, "query").unwrap_or_default())
}
