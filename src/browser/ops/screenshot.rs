// The `screenshot` operation: capture the work tab and answer where the file landed.

use std::sync::Arc;

use anyhow::Result;

use crate::browser::WebArgs;
use crate::browser::artifact;
use crate::browser::page::Page;
use crate::browser::tabs;
use crate::browser::url;
use crate::platform::stop::Stop;

pub(crate) fn run(
    setup: &crate::browser::lifecycle::Setup,
    args: &WebArgs,
    session: i64,
    stop: &Arc<Stop>,
) -> Result<String> {
    tabs::with_work(setup, session, |page: &Page| {
        let _hook = page.end_on_stop(stop);
        let bytes = page.screenshot(args.full_page, args.selector.as_deref())?;
        let site = url::site(&page.address()?);
        let path = artifact::save(&site, "png", &bytes)?;
        Ok(format!(
            "screenshot: {} bytes -> {}",
            bytes.len(),
            path.display()
        ))
    })
}
