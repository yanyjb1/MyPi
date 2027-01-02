// Number and money formats owned by the Main zone.

use crate::ui::tui::lang::Lang;

// Short number forms: `en` groups by thousands, `zh` by myriads.
pub fn compact(n: u64, lang: Lang) -> String {
    let units: &[(u64, &str)] = match lang {
        Lang::En => &[
            (1_000_000_000_000, "T"),
            (1_000_000_000, "B"),
            (1_000_000, "M"),
            (1_000, "K"),
        ],
        Lang::Zh => &[
            (1_000_000_000_000, "万亿"),
            (100_000_000, "亿"),
            (10_000, "万"),
        ],
    };
    for &(scale, suffix) in units {
        if n >= scale {
            return format!("{:.1}{suffix}", n as f64 / scale as f64);
        }
    }
    n.to_string()
}

// Exact numbers: `en` groups by three digits, `zh` by four.
pub fn exact(n: u64, lang: Lang) -> String {
    let digits = n.to_string();
    let width = digits.len();
    let group = match lang {
        Lang::En => 3,
        Lang::Zh => 4,
    };
    let mut out = String::with_capacity(width + width / group);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (width - i).is_multiple_of(group) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

// Money with a currency symbol; precision follows magnitude.
pub fn money(v: f64, symbol: &str) -> String {
    if !v.is_finite() || v <= 0.0 {
        return format!("{symbol}0.00");
    }
    if v >= 0.01 {
        return format!("{symbol}{v:.2}");
    }
    let digits = (-(v.log10().floor()) as i32 + 1).clamp(2, 8) as usize;
    format!("{symbol}{v:.digits$}")
}
