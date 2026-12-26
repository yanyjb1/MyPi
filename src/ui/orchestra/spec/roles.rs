// Batch role fan-out: a `from` CSV or a `count` replicates one role template into `<name>_<i>` keys.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};

use super::schema::RoleSpec;

// One expansion result: the concrete roles plus a category-name -> expanded-key map for `probe.who`.
pub(crate) struct Expanded {
    pub roles: BTreeMap<String, RoleSpec>,
    pub groups: BTreeMap<String, Vec<String>>,
}

// Fan every `from`/`count` role into concrete roles and leave ordinary roles untouched.
pub(crate) fn expand(raw: BTreeMap<String, RoleSpec>, base_dir: &Path) -> Result<Expanded> {
    let mut roles: BTreeMap<String, RoleSpec> = BTreeMap::new();
    let mut groups: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (name, role) in raw {
        let members: Vec<(BTreeMap<String, String>, Option<String>)> =
            match (&role.from, role.count) {
                (None, None) => {
                    let mut concrete = role;
                    concrete.group = name.clone();
                    if roles.insert(name.clone(), concrete).is_some() {
                        bail!("role `{name}` collides with an expanded role key");
                    }
                    continue;
                }
                (Some(_), Some(_)) => bail!("role `{name}` cannot set both `from` and `count`"),
                (Some(csv), None) if role.vars.is_empty() => {
                    let (header, rows) = read_csv(&base_dir.join(csv))
                        .with_context(|| format!("role `{name}` CSV `{csv}`"))?;
                    if rows.is_empty() {
                        bail!("role `{name}` CSV `{csv}` has no data rows");
                    }
                    let label_at = header.iter().position(|h| h == "label");
                    if header.len() == usize::from(label_at.is_some()) {
                        bail!("role `{name}` CSV `{csv}` has no vars columns besides `label`");
                    }
                    rows.into_iter()
                        .map(|row| {
                            let mut vars = BTreeMap::new();
                            let mut label = None;
                            for (i, value) in row.into_iter().enumerate() {
                                if Some(i) == label_at {
                                    label = Some(value);
                                } else {
                                    vars.insert(header[i].clone(), value);
                                }
                            }
                            (vars, label)
                        })
                        .collect()
                }
                (None, Some(count)) if role.vars.is_empty() => {
                    if count == 0 {
                        bail!("role `{name}` `count` must be at least 1");
                    }
                    (0..count)
                        .map(|i| {
                            let key = format!("{name}_{i}");
                            let vars = BTreeMap::from([
                                ("name".to_string(), key.clone()),
                                ("index".to_string(), i.to_string()),
                            ]);
                            let label = match &role.label {
                                Some(pattern) => substitute(pattern, &vars),
                                None => key,
                            };
                            (vars, Some(label))
                        })
                        .collect()
                }
                _ => bail!("template role `{name}` must not set `vars`"),
            };
        let mut keys = Vec::with_capacity(members.len());
        for (i, (vars, label)) in members.into_iter().enumerate() {
            let key = format!("{name}_{i}");
            let mut expanded = role.clone();
            expanded.from = None;
            expanded.count = None;
            expanded.group = name.clone();
            expanded.vars = vars;
            if label.is_some() {
                expanded.label = label;
            }
            if roles.insert(key.clone(), expanded).is_some() {
                bail!("expanded role key `{key}` collides with another role");
            }
            keys.push(key);
        }
        groups.insert(name, keys);
    }
    Ok(Expanded { roles, groups })
}

// Replace every `{{column}}` in `text`; unknown columns stay verbatim.
pub(crate) fn substitute(text: &str, vars: &BTreeMap<String, String>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(open) = rest.find("{{") {
        out.push_str(&rest[..open]);
        let after = &rest[open + 2..];
        match after.find("}}") {
            Some(close) => {
                let key = &after[..close];
                match vars.get(key) {
                    Some(value) => out.push_str(value),
                    None => {
                        out.push_str("{{");
                        out.push_str(key);
                        out.push_str("}}");
                    }
                }
                rest = &after[close + 2..];
            }
            None => {
                out.push_str(&rest[open..]);
                return out;
            }
        }
    }
    out.push_str(rest);
    out
}

// Read a CSV file: first record is the header, the rest are data rows checked against its width.
pub(crate) fn read_csv(path: &Path) -> Result<(Vec<String>, Vec<Vec<String>>)> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("cannot read CSV `{}`", path.display()))?;
    let mut records = parse_records(&text);
    if records.is_empty() {
        bail!("CSV `{}` is empty", path.display());
    }
    let header = records.remove(0);
    for (row_index, row) in records.iter().enumerate() {
        if row.len() != header.len() {
            bail!(
                "CSV `{}` row {} has {} columns, header has {}",
                path.display(),
                row_index + 1,
                row.len(),
                header.len()
            );
        }
    }
    Ok((header, records))
}

// Tokenize CSV text: quoted fields, `""` escapes, and empty lines skipped.
fn parse_records(text: &str) -> Vec<Vec<String>> {
    let mut records = Vec::new();
    let mut record: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut in_quotes = false;
    let mut has_content = false;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quotes {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    in_quotes = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' => {
                in_quotes = true;
                has_content = true;
            }
            ',' => {
                record.push(std::mem::take(&mut field));
                has_content = true;
            }
            '\r' => {}
            '\n' => {
                if has_content || !field.is_empty() {
                    record.push(std::mem::take(&mut field));
                    records.push(std::mem::take(&mut record));
                }
                record.clear();
                has_content = false;
            }
            _ => {
                field.push(c);
                has_content = true;
            }
        }
    }
    if has_content || !field.is_empty() {
        record.push(field);
        records.push(record);
    }
    records
}
