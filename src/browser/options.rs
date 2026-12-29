// What the browser domain needs when it starts or reclaims a browser.

#[derive(Debug)]
pub struct BrowserOptions {
    pub bin: Option<std::path::PathBuf>,
    pub profile_dir: Option<std::path::PathBuf>,
    pub idle: std::time::Duration,
    pub extra_args: Vec<String>,
}
