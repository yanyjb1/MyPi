// Retry policy, failure classes, and the notice one failure produces.

use std::time::Duration;

use super::live::Notice;
use crate::ipc::contract::Text;

// What one request is allowed to do before giving up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    // Retries after the first attempt.
    pub max_retries: u32,
    // The fixed wait between attempts.
    pub interval: Duration,
    // How long one attempt may wait for the first byte.
    pub timeout: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: 10,
            interval: Duration::from_secs(30),
            timeout: Duration::from_secs(120),
        }
    }
}

#[derive(Debug)]
pub enum Failure {
    // Nothing arrived at all: a timeout, a refused connection, a dead worker.
    NoResponse { source: String },
    // The host answered with a status outside 2xx.
    Http { status: u16, body: String },
    // The model placed tool calls the wire never closed into whole objects.
    BrokenCall { detail: String },
    // The user pressed escape.
    Cancelled,
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoResponse { source } => write!(f, "no response: {source}"),
            Self::Http { status, body } if body.trim().is_empty() => write!(f, "HTTP {status}"),
            Self::Http { status, body } => write!(f, "HTTP {status}: {}", body.trim()),
            Self::BrokenCall { detail } => write!(f, "{detail}"),
            Self::Cancelled => write!(f, "cancelled"),
        }
    }
}

impl std::error::Error for Failure {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Retry,
    Fatal,
}

// What is worth another attempt: nothing arrived, the host asked us to slow down, or the calls came back torn. A torn call ignores `emitted`, since a resend first drops the half-written lap.
pub fn classify(failure: &Failure, emitted: bool, cancelled: bool) -> Class {
    if cancelled {
        return Class::Fatal;
    }
    match failure {
        Failure::BrokenCall { .. } => Class::Retry,
        _ if emitted => Class::Fatal,
        Failure::NoResponse { .. } => Class::Retry,
        Failure::Http {
            status: 400 | 403 | 429,
            ..
        } => Class::Retry, //暂时为了HW的傻逼400/403,加一下自动重试，否则我要心跳骤停了😅
        Failure::Http { .. } | Failure::Cancelled => Class::Fatal,
    }
}

// The one line a watcher reads. A status error carries the host's body verbatim.
pub fn notice(failure: &Failure, timeout: Duration) -> Notice {
    let text = match failure {
        Failure::Http { status, body } if body.trim().is_empty() => {
            Text::error("http_status").args(serde_json::json!({"status": *status}))
        }
        Failure::Http { body, .. } => Text::upstream(body.as_str()),
        Failure::NoResponse { .. } => Text::warning("request_timeout")
            .args(serde_json::json!({"timeout": format!("{timeout:?}")})),
        Failure::BrokenCall { detail } => Text::upstream(detail.as_str()),
        Failure::Cancelled => Text::notice("interrupted"),
    };
    Notice { text }
}
