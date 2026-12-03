//! `data:` frames: the payload, the end marker, or nothing.

use anyhow::Result;

/// What one line turned out to be.
pub enum Frame {
    /// One event's payload, already stripped of the `data: ` prefix.
    Payload(String),
    /// The stream's end marker.
    Done,
    /// A blank line, a comment, an `event:` line: nothing a payload reader cares about.
    Skip,
}

/// One field's value: the name, a colon, and at most one space SSE leaves optional.
pub fn strip_field<'a>(line: &'a str, name: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(name)?.strip_prefix(':')?;
    Some(rest.strip_prefix(' ').unwrap_or(rest))
}

/// Classify one line.
pub fn frame(line: &str) -> Result<Frame> {
    let line = line.strip_suffix('\n').unwrap_or(line);
    let line = line.strip_suffix('\r').unwrap_or(line);

    let Some(payload) = strip_field(line, "data") else {
        return Ok(Frame::Skip);
    };
    if payload == "[DONE]" {
        return Ok(Frame::Done);
    }
    Ok(Frame::Payload(payload.to_string()))
}
