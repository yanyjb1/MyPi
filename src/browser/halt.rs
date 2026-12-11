// How this domain says why a call ended, so no layer reads an error's text.

use std::fmt;

// The user stopped the turn: hand back what is already produced, and do nothing more.
#[derive(Debug)]
pub(crate) struct Stopped;

// The socket under a call is gone: the page closed, or it was reattached under us.
#[derive(Debug)]
pub(crate) struct Reset;

// The element or context a call names is gone: the page moved on since it was read.
#[derive(Debug)]
pub(crate) struct Missing;

// The page answered nothing at all: its main thread is held, so no call to it will ever return.
#[derive(Debug)]
pub(crate) struct Silent;

impl fmt::Display for Stopped {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the call was stopped")
    }
}

impl fmt::Display for Reset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the connection was reset")
    }
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the element or tab is gone")
    }
}

impl fmt::Display for Silent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the page answered nothing; its main thread is held")
    }
}

impl std::error::Error for Stopped {}
impl std::error::Error for Reset {}
impl std::error::Error for Missing {}
impl std::error::Error for Silent {}

pub(crate) fn is_stopped(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Stopped>().is_some()
}

pub(crate) fn is_reset(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Reset>().is_some()
}

pub(crate) fn is_missing(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Missing>().is_some()
}

pub(crate) fn is_silent(e: &anyhow::Error) -> bool {
    e.downcast_ref::<Silent>().is_some()
}

// Whether a call may be retried on a fresh connection.
pub(crate) fn reconnectable(e: &anyhow::Error) -> bool {
    is_reset(e) || is_missing(e)
}
