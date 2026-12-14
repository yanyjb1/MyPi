// The name pools completion draws from, decoded from `call pools`.

use serde_json::Value;

use crate::ui::tui::zone::main::val::Val;

// One completion candidate for one level.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Candidate {
    pub value: String,
    pub detail: String,
}

// Model addresses, profile names and scoped skill names, ready for the completion engine.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Pools {
    pub models: Vec<Candidate>,
    pub profiles: Vec<Candidate>,
    pub skills: Vec<Candidate>,
}

impl Pools {
    // Decode the `pools` answer.
    pub fn of(answer: &Value) -> Pools {
        let models = answer
            .arr("models")
            .iter()
            .filter_map(|row| {
                let value = row.opt_str("address")?.to_string();
                let name = row.str("name");
                let detail = if name.is_empty() { row.str("id") } else { name };
                Some(Candidate {
                    value,
                    detail: detail.to_string(),
                })
            })
            .collect();
        let profiles = answer
            .arr("profiles")
            .iter()
            .filter_map(Value::as_str)
            .map(|name| Candidate {
                value: name.to_string(),
                detail: String::new(),
            })
            .collect();
        let skills = answer
            .arr("skills")
            .iter()
            .filter_map(|row| {
                Some(Candidate {
                    value: row.opt_str("id")?.to_string(),
                    detail: row.str("description").to_string(),
                })
            })
            .collect();
        Pools {
            models,
            profiles,
            skills,
        }
    }
}
