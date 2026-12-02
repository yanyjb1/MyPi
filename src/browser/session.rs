// A session's end: what the browser keeps for it is let go.

use crate::browser::{seen, tabs};

pub fn close_session(session: i64) {
    tabs::close_session(session);
    seen::forget(session);
}
