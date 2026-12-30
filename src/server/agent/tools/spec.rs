// What a tool is: its parameter table, one run, its summary, and what it hands back.

use anyhow::{Result, anyhow, bail};
use serde_json::{Value, json};

use super::contract::env::Env;
use super::contract::output::ToolOutput;
use super::contract::view::CallRecord;

// A parameter's type: it decides the manual's wording and how the value is read.
#[derive(Debug, Clone, Copy)]
pub enum Kind {
    Text,
    Number,

    // A 1-based line number and the words that line opens with; a bare number names a blank line.
    Axis,
    Flag,
    Object,
    Choice(&'static [&'static str]),
    TextList,
    Numbers,
    // An array of objects, each with the fields in this table, read by name rather than position.
    Objects(&'static [Param]),
}

// One parameter's declaration: its position in the table is its index.
#[derive(Debug, Clone, Copy)]
pub struct Param {
    // The name the model sees; nothing else names it.
    pub name: &'static str,
    pub kind: Kind,
    // Whether every call to this tool (or object item) must supply this field.
    pub required: bool,
    // The default, as text, converted per `kind`.
    pub default: Option<&'static str>,
    // The description the model reads.
    pub about: &'static str,
}

impl Param {
    // Required on every call: emitted in the schema's `required` list.
    pub const fn req(name: &'static str, kind: Kind, about: &'static str) -> Self {
        Self {
            name,
            kind,
            required: true,
            default: None,
            about,
        }
    }

    // Optional with no default: an absent value is absent, and the tool decides what that means.
    pub const fn new(name: &'static str, kind: Kind, about: &'static str) -> Self {
        Self {
            name,
            kind,
            required: false,
            default: None,
            about,
        }
    }

    // Optional with a default: absent means this text, converted per `kind`.
    pub const fn df(
        name: &'static str,
        kind: Kind,
        about: &'static str,
        default: &'static str,
    ) -> Self {
        Self {
            name,
            kind,
            required: false,
            default: Some(default),
            about,
        }
    }

    // The schema node this parameter takes.
    fn json(&self) -> Value {
        let about = match self.default {
            Some(default) => format!("{}. Omitted: {default}.", self.about.trim_end_matches('.')),
            None => self.about.to_string(),
        };
        match self.kind {
            Kind::Text => json!({"type": "string", "description": about}),
            Kind::Number => json!({"type": "integer", "description": about}),
            Kind::Axis => json!({
                "type": ["integer", "string"],
                "description": about,
            }),
            Kind::Flag => json!({"type": "boolean", "description": about}),
            Kind::Object => json!({"type": "object", "description": about}),
            Kind::Choice(list) => json!({"type": "string", "enum": list, "description": about}),
            Kind::TextList => json!({
                "type": "array",
                "items": {"type": "string"},
                "description": about,
            }),
            Kind::Numbers => json!({
                "type": "array",
                "items": {"type": "integer"},
                "description": about,
            }),
            Kind::Objects(fields) => {
                let mut item = serde_json::Map::new();
                item.insert("type".to_string(), json!("object"));
                item.insert(
                    "properties".to_string(),
                    Value::Object(
                        fields
                            .iter()
                            .map(|p| (p.name.to_string(), p.json()))
                            .collect(),
                    ),
                );
                let req: Vec<&str> = fields
                    .iter()
                    .filter(|p| p.required)
                    .map(|p| p.name)
                    .collect();
                if !req.is_empty() {
                    item.insert("required".to_string(), json!(req));
                }
                json!({
                    "type": "array",
                    "items": Value::Object(item),
                    "description": about,
                })
            }
        }
    }

    // The default as text, converted to a JSON value per its kind.
    fn typed_default(&self, text: &str) -> Value {
        match self.kind {
            Kind::Number | Kind::Axis => {
                text.parse::<i64>().map(|n| json!(n)).unwrap_or(Value::Null)
            }
            Kind::Flag => json!(text == "true" || text == "1"),
            _ => json!(text),
        }
    }
}

// One parameter table → the schema's properties, `intent` first; which fields a call needs is stated per `type`.
fn properties_of(tool: &Tool) -> serde_json::Map<String, Value> {
    let mut properties = serde_json::Map::new();
    properties.insert(
        "intent".to_string(),
        json!({
            "type": "string",
            "description": "Capitalized 2-6 word present participle; shown while the call runs. \
                            Emit it first."
        }),
    );
    for p in tool.params {
        properties.insert(p.name.to_string(), p.json());
    }
    properties
}

// One tool's manual: `intent` beside the tool's own fields, injected once here so no tool writes it out.
pub fn schema_of(tool: &Tool) -> Value {
    let mut required: Vec<&str> = vec!["intent"];
    required.extend(tool.params.iter().filter(|p| p.required).map(|p| p.name));
    let mut schema = serde_json::Map::new();
    schema.insert("type".to_string(), json!("object"));
    if !tool.fields.is_empty() {
        schema.insert("description".to_string(), json!(tool.fields));
    }
    schema.insert("properties".to_string(), Value::Object(properties_of(tool)));
    schema.insert("required".to_string(), json!(required));
    Value::Object(schema)
}

// The argument names a call may carry: `intent` plus the table, in table order.
fn taken(params: &'static [Param]) -> String {
    let mut names: Vec<&str> = vec!["intent"];
    names.extend(params.iter().map(|p| p.name));
    names.join(", ")
}

// One call's arguments, laid out by the parameter table's positions.
pub struct Args {
    params: &'static [Param],
    values: Vec<Value>,
}

impl Args {
    // Raw text → ordered arguments: read by table, fill defaults.
    pub fn fill(params: &'static [Param], raw: &str) -> Result<Self> {
        let text = raw.trim();
        let parsed: Value = if text.is_empty() {
            Value::Object(serde_json::Map::new())
        } else {
            serde_json::from_str(text).map_err(|e| anyhow!("arguments is not valid JSON: {e}"))?
        };
        let Value::Object(map) = parsed else {
            bail!("arguments must be a JSON object");
        };
        Self::from_map(params, &map)
    }

    // A table plus one object → ordered arguments; a stringified object parameter is read once as JSON.
    fn from_map(params: &'static [Param], map: &serde_json::Map<String, Value>) -> Result<Self> {
        // A field the table does not hold is a mistake about this tool, never a guess to drop.
        for key in map.keys() {
            if key == "intent" || params.iter().any(|p| p.name == key) {
                continue;
            }
            bail!(
                "this tool has no argument `{key}`; it takes {}",
                taken(params)
            );
        }
        let mut values = Vec::with_capacity(params.len());
        for p in params {
            let mut value = map.get(p.name).cloned().unwrap_or(Value::Null);
            if value.is_null()
                && let Some(d) = p.default
            {
                value = p.typed_default(d);
            }
            if matches!(p.kind, Kind::Object)
                && let Some(parsed) = value
                    .as_str()
                    .and_then(|text| serde_json::from_str::<Value>(text).ok())
                    .filter(Value::is_object)
            {
                value = parsed;
            }
            values.push(value);
        }
        Ok(Self { params, values })
    }

    // An array of strings; empty when absent.
    pub fn str_list(&self, i: usize) -> Result<Vec<String>> {
        let Some(value) = self.maybe(i) else {
            return Ok(Vec::new());
        };
        let array = value
            .as_array()
            .ok_or_else(|| self.wrong(i, "an array of strings"))?;
        let mut out = Vec::with_capacity(array.len());
        for element in array {
            out.push(
                element
                    .as_str()
                    .map(str::to_string)
                    .ok_or_else(|| self.wrong(i, "an array of strings"))?,
            );
        }
        Ok(out)
    }

    // An array of integers (or decimal strings); empty when absent.
    pub fn int_list(&self, i: usize) -> Result<Vec<i64>> {
        let Some(value) = self.maybe(i) else {
            return Ok(Vec::new());
        };
        let array = value
            .as_array()
            .ok_or_else(|| self.wrong(i, "an array of integers"))?;
        let mut out = Vec::with_capacity(array.len());
        for element in array {
            let num = match element {
                Value::Number(n) => n.as_i64(),
                Value::String(s) => s.trim().parse().ok(),
                _ => None,
            }
            .ok_or_else(|| self.wrong(i, "an array of integers"))?;
            out.push(num);
        }
        Ok(out)
    }

    fn name(&self, i: usize) -> &'static str {
        self.params.get(i).map(|p| p.name).unwrap_or("?")
    }

    // An array of objects: one Item per element, its fields read by name. Empty when absent.
    pub fn objects(&self, i: usize) -> Result<Vec<Item>> {
        let fields = match self.params.get(i).map(|p| p.kind) {
            Some(Kind::Objects(fields)) => fields,
            _ => bail!("no object array at position {i}"),
        };
        let outer = self.name(i);
        let Some(value) = self.maybe(i) else {
            return Ok(Vec::new());
        };
        let array = value
            .as_array()
            .ok_or_else(|| self.wrong(i, "an array of objects"))?;
        let mut out = Vec::with_capacity(array.len());
        for (at, element) in array.iter().enumerate() {
            let map = match element {
                Value::Object(map) => map.clone(),
                // A host that stringified a nested item costs nothing.
                Value::String(text) => match serde_json::from_str::<Value>(text) {
                    Ok(Value::Object(map)) => map,
                    _ => return Err(self.wrong(i, "an array of objects")),
                },
                _ => return Err(self.wrong(i, "an array of objects")),
            };
            for key in map.keys() {
                if fields.iter().any(|p| p.name == key) {
                    continue;
                }
                let names: Vec<&str> = fields.iter().map(|p| p.name).collect();
                bail!(
                    "`{outer}[{}]` has no field `{key}`; it takes {}",
                    at + 1,
                    names.join(", ")
                );
            }
            out.push(Item {
                outer,
                at: at + 1,
                fields,
                map,
            });
        }
        Ok(out)
    }

    fn at(&self, i: usize) -> Result<&Value> {
        match self.values.get(i) {
            Some(v) if !v.is_null() => Ok(v),
            Some(_) => bail!("missing argument `{}`", self.name(i)),
            None => bail!("no parameter at position {i}"),
        }
    }

    // Whether this one was given, for an optional parameter.
    fn maybe(&self, i: usize) -> Option<&Value> {
        self.values.get(i).filter(|v| !v.is_null())
    }

    fn wrong(&self, i: usize, want: &str) -> anyhow::Error {
        anyhow!("argument `{}` must be {want}", self.name(i))
    }

    pub fn str(&self, i: usize) -> Result<String> {
        self.at(i)?
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| self.wrong(i, "a string"))
    }

    pub fn int(&self, i: usize) -> Result<i64> {
        self.at(i)?
            .as_i64()
            .ok_or_else(|| self.wrong(i, "an integer"))
    }

    pub fn flag(&self, i: usize) -> Result<bool> {
        self.at(i)?
            .as_bool()
            .ok_or_else(|| self.wrong(i, "a boolean"))
    }

    pub fn choice(&self, i: usize) -> Result<String> {
        let s = self.str(i)?;
        match self.params.get(i).map(|p| p.kind) {
            Some(Kind::Choice(list)) if !list.contains(&s.as_str()) => {
                bail!("`{}` must be one of {}", self.name(i), list.join(" / "))
            }
            _ => Ok(s),
        }
    }

    // A value as is, given or not.
    pub fn opt_any(&self, i: usize) -> Option<&Value> {
        self.maybe(i)
    }

    pub fn opt_str(&self, i: usize) -> Result<Option<String>> {
        match self.values.get(i) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => v
                .as_str()
                .map(|s| Some(s.to_string()))
                .ok_or_else(|| self.wrong(i, "a string")),
        }
    }
}

// One element of an object array: its fields are named, read from the same table the schema is built from.
pub struct Item {
    // The array's own parameter name, and this element's 1-based position.
    outer: &'static str,
    at: usize,
    fields: &'static [Param],
    map: serde_json::Map<String, Value>,
}

impl Item {
    // `files[2]`: what an error calls this element.
    pub fn label(&self) -> String {
        format!("{}[{}]", self.outer, self.at)
    }

    // `files[2].path`: how an error names one field of one item.
    fn field_path(&self, name: &str) -> String {
        format!("{}.{name}", self.label())
    }

    fn param(&self, name: &str) -> Result<&'static Param> {
        self.fields
            .iter()
            .find(|p| p.name == name)
            .ok_or_else(|| anyhow!("`{}` has no field `{name}`", self.outer))
    }

    // The value as it stands, with the table's default filled in.
    fn value(&self, name: &str) -> Result<Value> {
        let p = self.param(name)?;
        let mut value = self.map.get(name).cloned().unwrap_or(Value::Null);
        if value.is_null()
            && let Some(d) = p.default
        {
            value = p.typed_default(d);
        }
        Ok(value)
    }

    fn wrong(&self, name: &str, want: &str) -> anyhow::Error {
        anyhow!("`{}` must be {want}", self.field_path(name))
    }

    pub fn text(&self, name: &str) -> Result<String> {
        self.value(name)?
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| self.wrong(name, "a string"))
    }

    pub fn opt_any(&self, name: &str) -> Result<Option<Value>> {
        match self.value(name)? {
            Value::Null => Ok(None),
            value => Ok(Some(value)),
        }
    }

    pub fn opt_str(&self, name: &str) -> Result<Option<String>> {
        match self.value(name)? {
            Value::Null => Ok(None),
            Value::String(text) => Ok(Some(text)),
            _ => Err(self.wrong(name, "a string")),
        }
    }

    pub fn int(&self, name: &str) -> Result<i64> {
        self.value(name)?
            .as_i64()
            .ok_or_else(|| self.wrong(name, "an integer"))
    }

    pub fn opt_int(&self, name: &str) -> Result<Option<i64>> {
        match self.value(name)? {
            Value::Null => Ok(None),
            value => value
                .as_i64()
                .map(Some)
                .ok_or_else(|| self.wrong(name, "an integer")),
        }
    }

    // A 1-based line number and the words the line opens with; an integer reads as the line alone.
    pub fn axis(&self, name: &str) -> Result<(usize, String)> {
        let one = |raw: &str| -> Result<(usize, String)> {
            let text = raw.trim();
            let (head, rest) = match text.split_once(|c: char| c.is_whitespace()) {
                Some((head, rest)) => (head, rest.trim()),
                None => (text, ""),
            };
            let line = head.parse::<usize>().map_err(|_| {
                self.wrong(name, "a line number, then the words that line opens with")
            })?;
            anyhow::ensure!(line >= 1, "`{}` is 1-based", self.field_path(name));
            Ok((line, rest.to_string()))
        };
        match self.value(name)? {
            Value::Number(n) => match n.as_i64() {
                Some(line) if line >= 1 => Ok((line as usize, String::new())),
                _ => Err(self.wrong(name, "a positive line number")),
            },
            Value::String(text) => one(&text),
            _ => Err(self.wrong(name, "a line number, then the words that line opens with")),
        }
    }

    pub fn choice(&self, name: &str) -> Result<String> {
        let text = self.text(name)?;
        match self.param(name)?.kind {
            Kind::Choice(list) if !list.contains(&text.as_str()) => {
                bail!(
                    "`{}` must be one of {}",
                    self.field_path(name),
                    list.join(" / ")
                )
            }
            _ => Ok(text),
        }
    }

    // A JSON object, or the string form of one.
    pub fn object(&self, name: &str) -> Result<Option<serde_json::Map<String, Value>>> {
        match self.value(name)? {
            Value::Null => Ok(None),
            Value::Object(map) => Ok(Some(map)),
            Value::String(text) => match serde_json::from_str::<Value>(&text) {
                Ok(Value::Object(map)) => Ok(Some(map)),
                _ => Err(self.wrong(name, "an object")),
            },
            _ => Err(self.wrong(name, "an object")),
        }
    }
}

// One call's live moments, beyond the start and the end the front door adds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ToolProgress {
    // More output. An increment; a front end appends it to a bounded buffer.
    Output(String),
}

// The signature of one run: the environment, the arguments, the progress line.
pub type Run = fn(&mut Env, &Args, &mut dyn FnMut(ToolProgress)) -> Result<ToolOutput>;

// How one call reads in a history listing.
pub type Summary = fn(&CallRecord) -> String;

#[derive(Clone, Copy)]
pub struct Tool {
    // The name the model calls it by, and the key the profile list uses.
    pub name: &'static str,
    // What the tool does, when to reach for it, what it answers. No field list.
    pub about: &'static str,
    // The schema's description: the fields each `type` needs, and what an omission means.
    pub fields: &'static str,
    // The parameter table; position is the index.
    pub params: &'static [Param],
    // The one entry point.
    pub run: Run,
    // The history summary; one per tool, no fallback.
    pub summary: Summary,
}

impl Tool {
    // The model-visible entry: name, manual, and the flat argument schema.
    pub fn definition(&self) -> crate::server::agent::contract::message::ToolDef {
        crate::server::agent::contract::message::ToolDef::function(
            self.name,
            self.about,
            schema_of(self),
        )
    }
}
