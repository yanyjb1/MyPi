// `delete` — only root sessions may be deleted; deleting a root removes its whole branch tree and anchored subagents.

use std::collections::HashSet;

use anyhow::Result;
use serde_json::{Value, json};

use crate::ipc::contract::Text;
use crate::server::api::route::i64_of;
use crate::server::api::{Api, Refuse};
use crate::server::storage::Table;
use crate::server::storage::query::{Cond, Order, Query, Sheet};

use super::emit;

// The rows this write removed; the api closes their streams once they are gone.
pub(crate) fn apply(api: &Api, viewer: &str, ask: &Value) -> Result<Vec<i64>, Refuse> {
    let session = i64_of(ask, "session")?;
    emit::require_writer(api, viewer, session)?;

    let reader = api.reader()?;
    let row = reader
        .session(session)?
        .ok_or_else(|| Refuse::new("no_session").args(json!({"session": session})))?;
    if row["anchor"].is_i64() {
        return Err(Refuse::new("child_delete"));
    }
    if row["parent"].is_i64() {
        return Err(Refuse::new("branch_delete"));
    }

    let branches = reader.tree_descendants(session)?;
    for id in &branches {
        if api.relay().busy(*id) {
            api.relay().notice(session, Text::warning("delete_busy"));
            return Err(Refuse::new("delete_busy"));
        }
    }

    let mut all_ranges = Vec::new();
    for id in &branches {
        all_ranges.extend(reader.ranges(*id)?);
    }
    let children = if all_ranges.is_empty() {
        Vec::new()
    } else {
        reader.query(
            &Query::new(Sheet::Sessions)
                .columns(&["id"])
                .filter(vec![Cond::Within("anchor", all_ranges)])
                .order("id", Order::Asc),
        )?
    };
    drop(reader);

    let mut seen = HashSet::new();
    let mut ids = Vec::new();
    for id in children
        .iter()
        .filter_map(|row| row["id"].as_i64())
        .chain(branches.into_iter())
    {
        if seen.insert(id) {
            ids.push(id);
        }
    }

    // The memos leave the database before the rows that hold them, one file per session.
    // The folder the config names, else the platform's downloads folder.
    let folder = {
        let named = api
            .cfg()
            .get(crate::server::config::KEY_CONFIG_SERVER_AGENT_TOOLS_MEMO_FOLDER);
        let named = named.trim();
        if named.is_empty() {
            crate::platform::env::downloads_dir()
        } else {
            crate::platform::env::expand(named)
        }
    };
    if let Some(folder) = folder {
        for id in &ids {
            api.writer()
                .export_memos(*id, &folder)
                .map_err(|_| Refuse::new("internal"))?;
        }
    }
    api.writer().delete_rows(Table::Sessions, &ids)?;
    for id in &ids {
        api.ledger().drop(*id);
    }
    Ok(ids)
}
