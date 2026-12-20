// Pure string facts the rule data names by string: verb identity and globbing.

// Strip directory prefix and `.exe` suffix from a command name and lowercase it.
pub(crate) fn verb_key(word: &str) -> String {
    let base = word.rsplit(['/', '\\']).next().unwrap_or(word);
    let lower = base.to_ascii_lowercase();
    lower.strip_suffix(".exe").unwrap_or(&lower).to_string()
}

// `*` matches any run of characters, `?` one character; the whole text must be covered.
pub(crate) fn glob(pattern: &str, text: &str, ci: bool) -> bool {
    let pat: Vec<char> = if ci {
        pattern.to_ascii_lowercase().chars().collect()
    } else {
        pattern.chars().collect()
    };
    let body: Vec<char> = if ci {
        text.to_ascii_lowercase().chars().collect()
    } else {
        text.chars().collect()
    };
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_p: Option<usize> = None;
    let mut star_t = 0usize;
    while ti < body.len() {
        if pi < pat.len() && (pat[pi] == '?' || pat[pi] == body[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pat.len() && pat[pi] == '*' {
            star_p = Some(pi);
            pi += 1;
            star_t = ti;
        } else if let Some(sp) = star_p {
            pi = sp + 1;
            star_t += 1;
            ti = star_t;
        } else {
            return false;
        }
    }
    while pi < pat.len() && pat[pi] == '*' {
        pi += 1;
    }
    pi == pat.len()
}
