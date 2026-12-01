// The `read` operation: navigate, wait for a page to settle, hand back prose or the DOM as a file.

use std::sync::Arc;
use std::time::Duration;

use anyhow::Result;

use crate::browser::WebArgs;
use crate::browser::artifact;
use crate::browser::driver::World;
use crate::browser::halt;
use crate::browser::html::{expression, html_to_markdown, scan};
use crate::browser::page::{Page, RENDER_WAIT, Settled};
use crate::browser::seen;
use crate::browser::tabs;
use crate::browser::url;
use crate::platform::stop::Stop;
use crate::server::config::rules::{Part, Rules};

// How long a body that painted nothing gets before it is asked once more.
const EMPTY_WAIT: Duration = Duration::from_secs(3);

pub(crate) fn run(
    setup: &crate::browser::lifecycle::Setup,
    args: &WebArgs,
    session: i64,
    rules: &Rules,
    stop: &Arc<Stop>,
) -> Result<String> {
    let target = match args.url.as_deref() {
        Some(raw) => Some(url::normalize(raw)?),
        None => None,
    };
    tabs::with_work(setup, session, |page: &Page| {
        let _hook = page.end_on_stop(stop);
        if let Some(target) = target.as_deref()
            && let Err(e) = page.navigate(target)
        {
            return match halt::is_stopped(&e) {
                true => Ok(empty()),
                false => Err(e),
            };
        }
        let (html, settled) = match target.is_some() {
            true => page.wait(RENDER_WAIT, stop)?,
            false => (page.html()?, Settled::Settled),
        };
        if html.is_empty() {
            return Ok(empty());
        }
        let address = match target.as_deref() {
            Some(target) => target.to_string(),
            None => page.address().unwrap_or_default(),
        };
        let opening = stamp(settled);
        if args.raw {
            return saved(&url::site(&address), &html, &opening);
        }
        answered(page, &address, rules, session, stop, &html, &opening)
    })
}

// What the answer says about how much of the page was there when it was read: a model that knows the read timed out can decide whether to read again.
fn stamp(settled: Settled) -> String {
    match settled {
        Settled::Settled => "page: settled\n".to_string(),
        Settled::Forced => {
            "page: read on a timeout, so content may still be missing; read again if it looks \
             incomplete\n"
                .to_string()
        }
    }
}

// One page read as prose: a site rule narrows it once, and every later step sees only that.
fn answered(
    page: &Page,
    address: &str,
    rules: &Rules,
    session: i64,
    stop: &Arc<Stop>,
    held: &str,
    opening: &str,
) -> Result<String> {
    let expression = expression(regions(address, rules));
    let mut found = match scan_of(page, &expression) {
        Some(found) => found,
        None => return prose(session, address, held, opening),
    };
    if found.text == 0 {
        let _ = stop.pause(EMPTY_WAIT);
        match scan_of(page, &expression) {
            Some(again) if again.text > 0 => found = again,
            _ => return prose(session, address, held, opening),
        }
    }
    let prose = html_to_markdown(&found.html);
    let mut text = opening.to_string();
    text.push_str(&seen::answer(session, address, &prose));
    text.push_str(&found.section(&url::site(address))?);
    Ok(text)
}

// The scan the page answers, or nothing when a stop or a reset ended the call: either way the DOM already in hand is the answer.
fn scan_of(page: &Page, expression: &str) -> Option<crate::browser::html::control::Scan> {
    let raw = page.eval(expression, World::Isolated).ok()?;
    scan(raw.as_str().unwrap_or_default()).ok()
}

// A document as this conversation reads pages: the prose, and the one card of what it now holds.
fn prose(session: i64, address: &str, html: &str, opening: &str) -> Result<String> {
    let markdown = html_to_markdown(html);
    if markdown.trim().is_empty() {
        return Ok(empty());
    }
    Ok(format!(
        "{opening}{}",
        seen::answer(session, address, &markdown)
    ))
}

// What a read says when it holds no page at all.
fn empty() -> String {
    "target url has no readable body".to_string()
}

// The rule that applies to an address; none reads the whole page, drops and all.
fn regions<'r>(address: &str, rules: &'r Rules) -> &'r [Part] {
    match split(address) {
        Some((host, path)) => rules.regions(&host, &path),
        None => &[],
    }
}

// The host and the path of an address; the query is not part of a rule's match.
fn split(address: &str) -> Option<(String, String)> {
    let parsed = ::url::Url::parse(address).ok()?;
    let host = parsed.host_str()?.to_string();
    Some((host, parsed.path().to_string()))
}

// The DOM never goes into the context: it is written out and the path is the answer.
fn saved(site: &str, html: &str, opening: &str) -> Result<String> {
    let path = artifact::save(site, "html", html.as_bytes())?;
    Ok(format!("{opening}html: {}", path.display()))
}
