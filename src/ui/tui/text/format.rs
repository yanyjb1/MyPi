// Path display and human units for counts and durations.

const VERBATIM: &str = r"\\?\";

// A path as this front end spells it: no windows `\\?\` prefix, forward slashes only.
fn plain(text: &str) -> String {
    let text = text.strip_prefix(VERBATIM).unwrap_or(text);
    if text.contains('\\') {
        text.replace('\\', "/")
    } else {
        text.to_string()
    }
}

// The last two components, no leading slash: `\\?\C:\Users\Arisha\AppData\Local\Temp` -> `Local/Temp`.
pub fn short(text: &str) -> String {
    let text = plain(text);
    let parts: Vec<&str> = text.split('/').filter(|part| !part.is_empty()).collect();
    match parts.len() {
        0 => "/".into(),
        1 => parts[0].into(),
        _ => format!("{}/{}", parts[parts.len() - 2], parts[parts.len() - 1]),
    }
}

// `path` as `base` names it: `./x` below the base, `.` for the base itself, `..` one level up, else as it stands.
pub fn relative(base: &str, path: &str) -> String {
    let text = plain(path);
    let base = plain(base);
    let base = base.trim_end_matches('/');
    if base.is_empty() {
        return text;
    }
    if let Some(rest) = text.strip_prefix(base) {
        if rest.is_empty() {
            return ".".to_string();
        }
        if let Some(rest) = rest.strip_prefix('/') {
            return format!("./{rest}");
        }
    }
    let parent = base
        .rsplit_once('/')
        .map(|(head, _)| if head.is_empty() { "/" } else { head });
    if parent == Some(text.as_str()) {
        return "..".to_string();
    }
    text
}

// A byte count: one decimal above 1 KiB, bare below it.
pub fn bytes(n: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    let n = n as f64;
    if n >= MIB {
        format!("{:.1} MB", n / MIB)
    } else if n >= KIB {
        format!("{:.1} KB", n / KIB)
    } else {
        format!("{} B", n as u64)
    }
}

// A duration in milliseconds, at whatever scale it reads best.
pub fn duration(ms: u64) -> String {
    const SEC: u64 = 1_000;
    const MIN: u64 = 60 * SEC;
    const HOUR: u64 = 60 * MIN;
    const DAY: u64 = 24 * HOUR;
    if ms < SEC {
        return format!("{ms}ms");
    }
    if ms < MIN {
        return format!("{:.1}s", ms as f64 / SEC as f64);
    }
    if ms < HOUR {
        let (m, s) = (ms / MIN, (ms % MIN) / SEC);
        return if s > 0 {
            format!("{m}m{s}s")
        } else {
            format!("{m}m")
        };
    }
    if ms < DAY {
        let (h, m) = (ms / HOUR, (ms % HOUR) / MIN);
        return if m > 0 {
            format!("{h}h{m}m")
        } else {
            format!("{h}h")
        };
    }
    let (d, h) = (ms / DAY, (ms % DAY) / HOUR);
    if h > 0 {
        format!("{d}d{h}h")
    } else {
        format!("{d}d")
    }
}
