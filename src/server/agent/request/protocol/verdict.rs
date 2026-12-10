// The verdict on what a reply's stream declared: silence, and the calls the wire never closed.

use super::super::retry::Failure;

// The verdict on a reply that delivered neither text nor one whole call. The write end holds no text and no call, so nothing was ever written down: the lap ended as nothing arriving, which is the one failure a resend answers whole.
pub(crate) fn silence(finish: Option<&str>) -> anyhow::Error {
    let why = match finish {
        Some(ending) => {
            format!("upstream ended on `{ending}` and delivered no text and no whole call")
        }
        None => "upstream closed the stream without a finish reason and delivered no text and no whole call".to_string(),
    };
    anyhow::Error::new(Failure::NoResponse { source: why })
}

// The verdict on calls the model placed and the wire never closed into one object.
pub(crate) fn broken_calls(count: usize, finish: Option<&str>) -> String {
    let calls = if count == 1 { "call" } else { "calls" };
    let ending = match finish {
        Some(ending) => format!("ended on `{ending}`"),
        None => "no finish reason".to_string(),
    };
    format!(
        "upstream sent {count} tool {calls} whose arguments never closed into one object ({ending})"
    )
}
