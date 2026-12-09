// One image result: the words it carries, where the file is, and the page that shows it.

// The shortest side a picture must reach to be worth showing the model.
pub(super) const MIN_SIDE: u32 = 250;

#[derive(Debug, Clone)]
pub(super) struct ImageHit {
    pub caption: String,
    pub image_url: String,
    pub source_url: String,
    pub provider: String,
}

impl ImageHit {
    pub(super) fn new(
        caption: impl Into<String>,
        image_url: impl Into<String>,
        source_url: impl Into<String>,
        provider: impl Into<String>,
    ) -> Self {
        Self {
            caption: clean(&caption.into()),
            image_url: image_url.into(),
            source_url: source_url.into(),
            provider: provider.into(),
        }
    }
}

// A caption with its markup gone: references decoded, tags dropped, every run of whitespace folded to one space.
pub(super) fn clean(raw: &str) -> String {
    let decoded = crate::platform::entities::decode(raw);
    let mut out = String::with_capacity(decoded.len());
    let mut in_tag = false;
    let mut spaced = true;
    for ch in decoded.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if in_tag => {}
            c if c.is_whitespace() => {
                if !spaced {
                    out.push(' ');
                    spaced = true;
                }
            }
            c => {
                out.push(c);
                spaced = false;
            }
        }
    }
    out.trim().to_string()
}
