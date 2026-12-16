// Optional sampling parameters carried by a model entry or a session override.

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

    // Apply `over` on top of `self`: any field set in `over` wins.
    pub fn merge(self, over: Self) -> Self {
        Self {
            temperature: over.temperature.or(self.temperature),
            top_p: over.top_p.or(self.top_p),
            seed: over.seed.or(self.seed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Sampling;

    #[test]
    fn merge_prefers_override_and_keeps_base() {
        let base = Sampling {
            temperature: Some(0.5),
            top_p: Some(0.9),
            seed: None,
        };
        let over = Sampling {
            temperature: Some(0.8),
            top_p: None,
            seed: Some(42),
        };
        assert_eq!(
            base.merge(over),
            Sampling {
                temperature: Some(0.8),
                top_p: Some(0.9),
                seed: Some(42),
            }
        );
    }

    #[test]
    fn empty_serializes_without_fields() {
        assert!(Sampling::default().is_empty());
        assert_eq!(serde_json::to_string(&Sampling::default()).unwrap(), "{}");
    }
}
