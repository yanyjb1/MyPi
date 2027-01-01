// One field at a time, as the caller named it.

use std::path::PathBuf;

use anyhow::Result;

use super::book::Inner;
use crate::server::agent::tools::contract::env::roster;
use crate::server::storage::{Row, Submit};

// One session-scoped change.
#[derive(Debug, Clone)]
pub enum Change {
    Model {
        provider: String,
        model: String,
        // Whether the new model takes image parts; a switch reaches the tool side too.
        vision: bool,
        // Effective sampling for the new model (model default merged with session override).
        sampling: crate::server::config::Sampling,
        auto_compact: Option<u64>,
    },
    Cwd(PathBuf),
}

// Land one change on the session's rows; a booked session takes it live too, and a `Cwd` answers the directory it landed on.
pub(crate) fn apply(inner: &Inner, session: i64, change: Change) -> Result<Option<PathBuf>> {
    let handle = inner.slots.get(session);
    match change {
        Change::Model {
            provider,
            model,
            vision,
            sampling,
            auto_compact,
        } => {
            if inner.settings.scrooge {
                anyhow::bail!("this loop does not allow a model change mid-session");
            }
            if let Some(handle) = &handle {
                {
                    let mut config = handle.config_mut();
                    config.provider = provider.clone();
                    config.model = model.clone();
                    config.effort = crate::server::config::Effort::Auto;
                    config.sampling = sampling;
                    config.auto_compact = auto_compact;
                }
                // A new model is a new session for the headers: nothing minted survives the switch.
                handle.headers.renew_session();
                handle.env().vision = vision;
                handle.env().models =
                    roster(&inner.defaults.models, &format!("{provider}:{model}"));
            }
            inner.writer.push(Submit {
                rows: vec![Row::Switch {
                    session,
                    model: Some((provider, model)),
                }],
            })?;
        }
        Change::Cwd(path) => {
            // `/cdp` asks only whether the directory exists; `cd` answers where it may stand.
            let base = match &handle {
                Some(handle) => handle.cwd(),
                None => {
                    let reader = inner.reader.reader()?;
                    let row = reader
                        .session(session)?
                        .ok_or_else(|| anyhow::anyhow!("no session {session}"))?;
                    PathBuf::from(row["cwd"].as_str().unwrap_or_default())
                }
            };
            let real = crate::server::agent::tools::workspace::resolve_dir(
                &base,
                &path.to_string_lossy(),
            )?;
            if let Some(handle) = &handle {
                handle.chdir(real.clone());
                // The tree the loader held answered for the directory left behind; a new footing is a new tree.
                handle.env().run.lang.clear();
            }
            // A move that lands where the session already stands is no row change.
            if real != base {
                inner.writer.push(Submit {
                    rows: vec![Row::MoveCwd {
                        session,
                        cwd: real.to_string_lossy().into_owned(),
                    }],
                })?;
            }
            return Ok(Some(real));
        }
    }
    Ok(None)
}
