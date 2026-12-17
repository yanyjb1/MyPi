// Static clock-based narration rules (`at` / `every`).

use std::collections::BTreeMap;

use super::spec::NarrateRule;

// One resolved narration delivery for a tick.
#[derive(Debug, Clone)]
pub(crate) struct Delivery {
    pub to: String,
    pub recipients: Vec<String>,
    pub text: String,
}

#[derive(Debug, Default)]
pub(crate) struct Narrator {
    rules: Vec<NarrateRule>,
}

impl Narrator {
    pub(crate) fn new(rules: Vec<NarrateRule>) -> Self {
        Self { rules }
    }

    // Resolve all scheduled narration rules hitting `tick`.
    pub(crate) fn deliver_for(&self, tick: usize, roles: &[String]) -> Vec<Delivery> {
        let mut out = Vec::new();
        for rule in &self.rules {
            if !clock_matches(rule, tick) {
                continue;
            }
            let text = rule.say.replace("{{tick}}", &tick.to_string());
            let recipients = if rule.to == "all" {
                roles.to_vec()
            } else {
                vec![rule.to.clone()]
            };
            out.push(Delivery {
                to: rule.to.clone(),
                recipients,
                text,
            });
        }
        out
    }

    // Whether any rule can still fire in `after_tick < t < max_ticks`.
    pub(crate) fn has_future(&self, after_tick: usize, max_ticks: usize) -> bool {
        if after_tick + 1 >= max_ticks {
            return false;
        }
        self.rules.iter().any(|r| {
            if let Some(at) = r.at
                && at > after_tick
                && at < max_ticks
            {
                return true;
            }
            if let Some(step) = r.every {
                let next = ((after_tick / step) + 1) * step;
                if next < max_ticks {
                    return true;
                }
            }
            false
        })
    }
}

fn clock_matches(rule: &NarrateRule, tick: usize) -> bool {
    let at_hit = rule.at.is_some_and(|t| t == tick);
    let every_hit = rule.every.is_some_and(|step| tick > 0 && tick % step == 0);
    at_hit || every_hit
}

// Append scheduled deliveries into per-role inboxes.
pub(crate) fn enqueue(inboxes: &mut BTreeMap<String, Vec<String>>, deliveries: &[Delivery]) {
    for d in deliveries {
        for role in &d.recipients {
            if let Some(box_) = inboxes.get_mut(role) {
                box_.push(d.text.clone());
            }
        }
    }
}
