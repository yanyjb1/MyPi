use serde::Deserialize;

// One DevTools target: what a tab is keyed by, and the socket to speak CDP on.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Target {
    pub id: String,
    #[serde(rename = "type", default)]
    pub kind: String, // `page` for a tab, `iframe` for what a page holds
    #[serde(default)]
    pub url: String,
    #[serde(rename = "webSocketDebuggerUrl", default)]
    pub ws_url: String,
}
