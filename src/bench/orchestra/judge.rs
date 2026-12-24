// Built-in orchestra judge: a fixed three-round script aligned with `ui::orchestra::runtime::judge`.

use std::io::{self, BufRead, Write};

use anyhow::Result;
use serde_json::{Value, json};

// The full scripted call sequence: round 0 say/wake/next_round, round 1 say/wake/probe/next_round, round 2 say/wake/stop.
pub(crate) fn plan_calls(roles: &[String]) -> Vec<Value> {
    let say = |text: &str| json!({"call": "say", "args": { "to": "all", "text": text }});
    let wake = || {
        let mut map = serde_json::Map::new();
        for role in roles {
            map.insert(role.clone(), Value::String("please respond".to_string()));
        }
        json!({"call": "wake", "args": Value::Object(map)})
    };
    let probe = || json!({"call": "probe", "args": { "who": roles, "ask": ["ping"], "times": 1 }});
    let next_round = || json!({"call": "next_round"});
    let stop = || json!({"call": "stop"});
    vec![
        say("round 0"),
        wake(),
        next_round(),
        say("round 1"),
        wake(),
        probe(),
        next_round(),
        say("round 2"),
        wake(),
        stop(),
    ]
}

// Read engine events from stdin and answer each with the next scripted call on stdout.
pub fn run_judge() -> Result<()> {
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut plan: Vec<Value> = Vec::new();
    let mut index = 0usize;
    let mut started = false;
    for line in stdin.lock().lines() {
        let line = line?;
        let Ok(event) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        match event["event"].as_str() {
            Some("start") => {
                let roles: Vec<String> = event["roles"]
                    .as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|v| v["name"].as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default();
                if roles.is_empty() {
                    anyhow::bail!("bench judge received empty `roles` in `start` event");
                }
                plan = plan_calls(&roles);
                index = 0;
                emit(&mut out, &plan[index])?;
                started = true;
            }
            Some("result") => {
                if !started {
                    continue;
                }
                index += 1;
                if index < plan.len() {
                    emit(&mut out, &plan[index])?;
                } else {
                    break;
                }
            }
            Some("end") => break,
            _ => {}
        }
    }
    Ok(())
}

fn emit<W: Write>(out: &mut W, call: &Value) -> io::Result<()> {
    serde_json::to_writer(&mut *out, call)?;
    out.write_all(b"\n")?;
    out.flush()
}
