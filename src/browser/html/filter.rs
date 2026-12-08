// The whole subtrees and class tokens no page is read for, whatever site it came from: the scan removes them before any site rule runs, so the prose and the controls it answers are both already free of them.

pub(crate) const DROP: [&str; 12] = [
    "script", "style", "noscript", "template", "svg", "canvas", "iframe", "object", "embed", "nav",
    "footer", "aside",
];

pub(crate) const CHROME: [&str; 14] = [
    "nav",
    "navbar",
    "menu",
    "sidebar",
    "breadcrumb",
    "footer",
    "cookie",
    "advert",
    "ads",
    "share",
    "social",
    "subscribe",
    "newsletter",
    "related",
];
