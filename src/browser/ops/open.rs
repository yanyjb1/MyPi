// The `open` operation: navigate the work tab and answer where it went.

use std::sync::Arc;

use anyhow::Result;

use crate::browser::WebArgs;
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
    let target = match args.url.as_deref() {
        Some(address) => url::normalize(address)?,
        None => "about:blank".to_string(),
    };
    tabs::with_work_at(
        setup,
        session,
        Some(&target),
        |page: &Page, already_navigated| {
            let _hook = page.end_on_stop(stop);
            if already_navigated {
                page.mark_navigated();
            } else if let Err(e) = page.navigate(&target) {
                return Err(anyhow::anyhow!("opening {target} failed: {e}"));
            }
            Ok(format!("opened: {target}"))
        },
    )
}
