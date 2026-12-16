// Optional sampling parameters carried by a model entry in `models.yml`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Sampling {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
}

impl Sampling {
    pub fn is_empty(&self) -> bool {
        self.temperature.is_none() && self.top_p.is_none() && self.seed.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::Sampling;

    #[test]
    fn empty_serializes_without_fields() {
        assert!(Sampling::default().is_empty());
        assert_eq!(serde_json::to_string(&Sampling::default()).unwrap(), "{}");
    }
}
