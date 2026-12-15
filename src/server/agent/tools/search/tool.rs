// The `search` tool: one engine or one image source, one query, results merged.

use anyhow::Result;

use super::super::contract::env::Env;
use super::super::contract::output::ToolOutput;
use super::super::contract::view::CallRecord;
use super::super::spec::{Args, Kind, Param, Tool, ToolProgress};
use super::super::summary;
use super::image;

const QUERY: usize = 0;
const PROVIDER: usize = 1;
#[cfg(feature = "browser")]
const PAGES: usize = 2;
#[cfg(feature = "browser")]
const LIMIT: usize = 3;
#[cfg(not(feature = "browser"))]
const LIMIT: usize = 2;

// The text engines and Bing's image source exist only in a browser build, so each build contributes its own names.
#[cfg(feature = "browser")]
const ENGINES: &[&str] = crate::browser::ENGINES;
#[cfg(not(feature = "browser"))]
const ENGINES: &[&str] = &[];
#[cfg(feature = "browser")]
const BROWSER_IMAGE: &[&str] = &[image::BING];
#[cfg(not(feature = "browser"))]
const BROWSER_IMAGE: &[&str] = &[];

const ACCEPTED: usize = ENGINES.len() + image::NAMES.len() + BROWSER_IMAGE.len();

// Every name the one `provider` field accepts: engines, then the open image sources, then the browser one.
const PROVIDERS: &[&str] = &joined::<ACCEPTED>([ENGINES, image::NAMES, BROWSER_IMAGE]);

const fn joined<const N: usize>(parts: [&[&'static str]; 3]) -> [&'static str; N] {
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

// The provider's description follows the build, because the text engines exist only with the browser.
#[cfg(feature = "browser")]
const PROVIDER_ABOUT: &str = "The one source this query runs against. Text engines: google, bing, \
     baidu. Image sources, by IMAGE: label: IMAGE:wikimedia (encyclopedic), IMAGE:openverse (openly \
     licensed), IMAGE:nasa (space and earth), IMAGE:europe_pmc (biomedical paper figures), \
     IMAGE:openi (biomedical paper figures), IMAGE:met (museum art), IMAGE:sciencebase (USGS earth \
     science), IMAGE:zenodo (deposited paper figures), IMAGE:inaturalist (wildlife photos), \
     IMAGE:gbif (specimens, best by species name), IMAGE:pubchem (one 2D structure per compound \
     name), IMAGE:bing (general web image search, widest reach).";
#[cfg(not(feature = "browser"))]
const PROVIDER_ABOUT: &str = "The one image source this query runs against, by its IMAGE: label: \
     IMAGE:wikimedia (encyclopedic), IMAGE:openverse (openly licensed), IMAGE:nasa (space and \
     earth), IMAGE:europe_pmc (biomedical paper figures), IMAGE:openi (biomedical paper figures), \
     IMAGE:met (museum art), IMAGE:sciencebase (USGS earth science), IMAGE:zenodo (deposited paper \
     figures), IMAGE:inaturalist (wildlife photos), IMAGE:gbif (specimens, best by species name), \
     IMAGE:pubchem (one 2D structure per compound name).";

const QUERY_ARG: Param = Param::new(
    "query",
    Kind::Text,
    "The search words, passed through verbatim.",
);
const PROVIDER_ARG: Param = Param::new("provider", Kind::Choice(PROVIDERS), PROVIDER_ABOUT);
const LIMIT_ARG: Param = Param::df(
    "limit",
    Kind::Number,
    "For an image source: how many pictures to return.",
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
const PARAMS: &[Param] = &[QUERY_ARG, PROVIDER_ARG, PAGES_ARG, LIMIT_ARG];
#[cfg(not(feature = "browser"))]
const PARAMS: &[Param] = &[QUERY_ARG, PROVIDER_ARG, LIMIT_ARG];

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
