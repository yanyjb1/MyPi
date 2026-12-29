// OSC 52: text to the terminal's clipboard, no dependency and no subprocess.

// One escape sequence carrying `text` as the system clipboard.
pub(crate) fn osc52(text: &str) -> String {
    format!(
        "\x1b]52;c;{}\x1b\\",
        crate::platform::base64::encode(text.as_bytes())
    )
}
