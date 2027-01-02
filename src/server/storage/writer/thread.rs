//! The writer thread: the only place that touches the write connection. One job at a time,
//! carried out and answered.

use std::sync::mpsc::Receiver;

use super::super::write::apply::{UsageChange, apply};
use super::Store;
use super::handle::UsageEpochs;
use super::job::{Answer, Job, What};

/// Serve jobs until every handle is gone.
pub(crate) fn run(work: Receiver<Job>, mut store: Store, epochs: UsageEpochs) {
    while let Ok(job) = work.recv() {
        let answer = match job.what {
            What::Close => {
                // The thread ends here: the connection closes with it.
                let answer = store.shut();
                let _ = job.back.send(answer.map(|()| Answer::Done));
                return;
            }
            What::Submit(submit) => apply(&mut store.conn, submit).map(|(landed, change)| {
                match change {
                    UsageChange::None => {}
                    UsageChange::Append => epochs.bump_append(),
                    UsageChange::Structural => epochs.bump_structural(),
                }
                Answer::Landed(landed)
            }),
            What::Rewind(target) => store.rewind(target).map(|id| {
                epochs.bump_structural();
                Answer::Session(id)
            }),
            What::DeleteRows(table, ids) => store.delete_rows(table, &ids).map(|n| {
                if n > 0 {
                    epochs.bump_structural();
                }
                Answer::Rows(n)
            }),
            What::Export { session, dir } => store.export_memos(session, &dir).map(Answer::Export),
        };
        let _ = job.back.send(answer);
    }
}
