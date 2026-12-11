#[derive(Debug, Clone)]
pub struct WebArgs {
    pub op: String,
    pub url: Option<String>,
    pub raw: bool,
    pub operable: bool, // read the current tab's operable control list in full, instead of page content
    pub query: Option<String>,
    pub provider: Option<String>,
    pub pages: u32,
    pub selector: Option<String>,
    pub value: Option<serde_json::Value>,
    pub full_page: bool,
    pub main: bool, // eval in the page's own world rather than the isolated one
}
