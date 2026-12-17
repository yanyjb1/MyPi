// Narrator rule compilation, tick-based scheduling, and `when` regex matching.

use anyhow::{Context, Result};
use regex::Regex;

use super::super::spec::{CircleAction, NarrateRule};

// One compiled narrator rule ready to evaluate each tick.
#[derive(Debug)]
pub(crate) struct CompiledRule {
    pub at: Option<usize>,
    pub every: Option<usize>,
    pub when: Option<CompiledWhen>,
    pub to: Option<String>,
    pub say: Option<String>,
    pub join: Option<CircleAction>,
    pub leave: Option<CircleAction>,
}

#[derive(Debug)]
pub(crate) struct CompiledWhen {
    pub from: Option<String>,
    pub regex: Regex,
}

#[derive(Debug, Default)]
pub(crate) struct Narrator {
    rules: Vec<CompiledRule>,
}

impl Narrator {
    pub(crate) fn compile(rules: &[NarrateRule]) -> Result<Self> {
        let mut compiled = Vec::with_capacity(rules.len());
        for rule in rules {
            let when = match &rule.when {
                Some(w) => Some(CompiledWhen {
                    from: w.from.clone(),
                    regex: Regex::new(&w.pattern)
                        .with_context(|| format!("invalid narrate regex `{}`", w.pattern))?,
                }),
                None => None,
            };
            compiled.push(CompiledRule {
                at: rule.at,
                every: rule.every,
                when,
                to: rule.to.clone(),
                say: rule.say.clone(),
                join: rule.join.clone(),
                leave: rule.leave.clone(),
            });
        }
        Ok(Narrator { rules: compiled })
    }

    // Rules triggered by the clock for a given tick (`at` or `every`, without `when`).
    pub(crate) fn scheduled_for(&self, tick: usize) -> Vec<&CompiledRule> {
        self.rules
            .iter()
            .filter(|r| r.when.is_none() && clock_matches(r, tick))
            .collect()
    }

    // Rules with `when` that match a role's utterance during `tick`.
    pub(crate) fn matching_when(&self, tick: usize, sender: &str, text: &str) -> Vec<&CompiledRule> {
        self.rules
            .iter()
            .filter(|r| {
                let Some(when) = &r.when else {
                    return false;
                };
                if (r.at.is_some() || r.every.is_some()) && !clock_matches(r, tick) {
                    return false;
                }
                if let Some(from) = &when.from
                    && from != sender
                {
                    return false;
                }
                when.regex.is_match(text)
            })
            .collect()
    }

    // Whether any clock-based rule can still fire in `after_tick < t <= max_ticks`.
    pub(crate) fn has_future_scheduled(&self, after_tick: usize, max_ticks: usize) -> bool {
        if after_tick >= max_ticks {
            return false;
        }
        self.rules.iter().any(|r| {
            if r.when.is_some() {
                return false;
            }
            if let Some(at) = r.at
                && at > after_tick
                && at <= max_ticks
            {
                return true;
            }
            if let Some(step) = r.every {
                let next = ((after_tick / step) + 1) * step;
                if next <= max_ticks {
                    return true;
                }
            }
            false
        })
    }
}

fn clock_matches(rule: &CompiledRule, tick: usize) -> bool {
    let at_hit = rule.at.is_some_and(|t| t == tick);
    let every_hit = rule.every.is_some_and(|step| tick > 0 && tick % step == 0);
    at_hit || every_hit
}

// Replace `{{tick}}` inside narrator `say` text.
pub(crate) fn render_say(template: &str, tick: usize) -> String {
    template.replace("{{tick}}", &tick.to_string())
}
