// The `read` operation: navigate, wait for a page to settle, then hand back one filtered read of it.

use std::sync::Arc;

use anyhow::{Result, anyhow};

use crate::browser::WebArgs;
use crate::browser::artifact;
use crate::browser::driver::World;
use crate::browser::halt;
use crate::browser::html::{expression, scan};
use crate::browser::page::{Page, RENDER_WAIT, Settled};
use crate::browser::seen;
use crate::browser::tabs;
use crate::browser::url;
use crate::platform::html::html_to_markdown;
use crate::platform::stop::Stop;
use crate::server::config::rules::{Part, Rules};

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
    tabs::with_work_at(
        setup,
        session,
        target.as_deref(),
        |page: &Page, already_navigated| {
            let _hook = page.end_on_stop(stop);
            let settled = match target.as_deref() {
                Some(target) => {
                    if already_navigated {
                        page.mark_navigated();
                    } else {
                        let same = page
                            .address()
                            .ok()
                            .is_some_and(|cur| same_url(&cur, target));
                        if !same && let Err(e) = page.navigate(target) {
                            return match halt::is_stopped(&e) {
                                true => Ok(empty()),
                                false => Err(e),
                            };
                        }
                    }
                    page.wait(RENDER_WAIT, stop)?
                }
                None => Settled::Settled,
            };
            let address = match target.as_deref() {
                Some(target) => target.to_string(),
                None => page.address()?,
            };
            let opening = stamp(settled);
            let site = url::site(&address);
            let raw = page.eval(&expression(regions(&address, rules)), World::Isolated)?;
            let answer = raw
                .as_str()
                .ok_or_else(|| anyhow!("the page scan answered no text"))?;
            let found = scan(answer)?;
            if args.operable {
                return Ok(found.operable());
            }
            if found.text == 0 {
                // A read that found nothing still carries the stamp: a page read on a timeout must not look like one that settled empty.
                return Ok(format!("{opening}{}", empty()));
            }
            if args.raw {
                return saved(&site, &found.html, &opening);
            }
            let prose = html_to_markdown(&found.html, &address);
            let mut text = opening;
            text.push_str(&seen::answer(session, &address, &prose));
            text.push_str(&found.section(&site)?);
            Ok(text)
        },
    )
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
    crate::platform::url::split_host_path(address)
}

// The DOM never goes into the context: the filtered page is written out and the path is the answer.
fn saved(site: &str, html: &str, opening: &str) -> Result<String> {
    let path = artifact::save(site, "html", html.as_bytes())?;
    Ok(format!("{opening}html: {}", path.display()))
}

fn same_url(a: &str, b: &str) -> bool {
    a.trim_end_matches('/') == b.trim_end_matches('/')
}
