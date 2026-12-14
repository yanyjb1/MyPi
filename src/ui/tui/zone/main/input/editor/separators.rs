// The block boundary set: word motion stops at a hard character or a script change.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Latin,
    Han,
    Kana,
    Hangul,
    Greek,
    Cyrillic,
    Other,
}

const HARD: &[char] = &[
    ' ', '\t', '\n', '\r', ',', ';', ':', '!', '?', '\'', '"', '(', ')', '[', ']', '{', '}', '<',
    '>', '|', '&', '%', '$', '#', '@', '=', '+', '*', '^', '`', '/', '，', '。', '、', '；', '：',
    '？', '！', '“', '”', '‘', '’', '（', '）', '【', '】', '《', '》', '「', '」', '『', '』',
    '—', '…', '·', '～',
];

pub fn is_hard(c: char) -> bool {
    HARD.contains(&c)
}

pub fn joins(kind: Class, c: char) -> bool {
    matches!(c, '.' | '_' | '-') || class(c) == kind
}

pub fn class(c: char) -> Class {
    match u32::from(c) {
        0x30..=0x39 | 0x41..=0x5A | 0x61..=0x7A | 0xC0..=0x24F => Class::Latin,
        0x370..=0x3FF | 0x1F00..=0x1FFF => Class::Greek,
        0x400..=0x52F => Class::Cyrillic,
        0x1100..=0x11FF | 0x3130..=0x318F | 0xA960..=0xA97F | 0xAC00..=0xD7FF => Class::Hangul,
        0x3040..=0x30FF | 0x31F0..=0x31FF => Class::Kana,
        0x3400..=0x4DBF | 0x4E00..=0x9FFF | 0xF900..=0xFAFF | 0x20000..=0x2FA1F => Class::Han,
        _ => Class::Other,
    }
}
