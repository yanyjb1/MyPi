//! Key kinds, defaults, values, and the typed handle a reader holds.

use std::marker::PhantomData;

use serde_json::{Value as Json, json};
use serde_yaml::Value as Yaml;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Bool,
    Int,
    Float,
    Text,
    List,
    BoolOrInt,
}

#[derive(Debug, Clone, Copy)]
pub enum DefaultValue {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(&'static str),
    List(&'static [&'static str]),
    Null,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    List(Vec<String>),
    BoolOrInt(BoolOrInt),
    Null,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoolOrInt {
    Bool(bool),
    Int(i64),
}

#[derive(Debug)]
pub struct Key {
    pub full: &'static str,
    pub head: &'static str,
    pub path: &'static str,
    pub name: &'static str,
    pub kind: Kind,
    pub default: DefaultValue,
    pub comment: &'static str,
}

// One declared key, carrying the Rust type its value is read as.
pub struct TypedKey<T> {
    key: &'static Key,
    marker: PhantomData<fn() -> T>,
}

impl<T> TypedKey<T> {
    pub const fn new(key: &'static Key) -> Self {
        Self {
            key,
            marker: PhantomData,
        }
    }

    pub const fn full(&self) -> &'static str {
        self.key.full
    }

    pub const fn key(&self) -> &'static Key {
        self.key
    }
}

impl<T> Clone for TypedKey<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for TypedKey<T> {}

// What a reader may ask for: one Rust type per key kind, taken from the merged value.
pub trait ConfigValue: Sized {
    fn extract(value: &Value) -> Option<Self>;

    fn fallback(default: DefaultValue) -> Self;
}

impl ConfigValue for bool {
    fn extract(value: &Value) -> Option<Self> {
        match value {
            Value::Bool(flag) => Some(*flag),
            _ => None,
        }
    }

    fn fallback(default: DefaultValue) -> Self {
        match default {
            DefaultValue::Bool(flag) => flag,
            _ => false,
        }
    }
}

impl ConfigValue for i64 {
    fn extract(value: &Value) -> Option<Self> {
        value.as_int()
    }

    fn fallback(default: DefaultValue) -> Self {
        match default {
            DefaultValue::Int(number) => number,
            _ => 0,
        }
    }
}

impl ConfigValue for f64 {
    fn extract(value: &Value) -> Option<Self> {
        match value {
            Value::Float(number) => Some(*number),
            _ => None,
        }
    }

    fn fallback(default: DefaultValue) -> Self {
        match default {
            DefaultValue::Float(number) => number,
            _ => 0.0,
        }
    }
}

impl ConfigValue for String {
    fn extract(value: &Value) -> Option<Self> {
        value.as_text().map(str::to_string)
    }

    fn fallback(default: DefaultValue) -> Self {
        match default {
            DefaultValue::Text(text) => text.to_string(),
            _ => String::new(),
        }
    }
}

impl ConfigValue for Option<String> {
    fn extract(value: &Value) -> Option<Self> {
        match value {
            Value::Text(text) => Some(Some(text.clone())),
            Value::Null => Some(None),
            _ => None,
        }
    }

    fn fallback(default: DefaultValue) -> Self {
        match default {
            DefaultValue::Text(text) => Some(text.to_string()),
            _ => None,
        }
    }
}

impl ConfigValue for Vec<String> {
    fn extract(value: &Value) -> Option<Self> {
        value.as_list().map(<[String]>::to_vec)
    }

    fn fallback(default: DefaultValue) -> Self {
        match default {
            DefaultValue::List(items) => items.iter().map(|s| s.to_string()).collect(),
            _ => Vec::new(),
        }
    }
}

impl ConfigValue for BoolOrInt {
    fn extract(value: &Value) -> Option<Self> {
        match value {
            Value::BoolOrInt(flag) => Some(*flag),
            Value::Bool(flag) => Some(BoolOrInt::Bool(*flag)),
            Value::Int(number) => Some(BoolOrInt::Int(*number)),
            _ => None,
        }
    }

    fn fallback(default: DefaultValue) -> Self {
        match default {
            DefaultValue::Bool(flag) => BoolOrInt::Bool(flag),
            DefaultValue::Int(number) => BoolOrInt::Int(number),
            _ => BoolOrInt::Bool(false),
        }
    }
}

impl DefaultValue {
    pub fn value(self) -> Value {
        match self {
            DefaultValue::Bool(b) => Value::Bool(b),
            DefaultValue::Int(i) => Value::Int(i),
            DefaultValue::Float(f) => Value::Float(f),
            DefaultValue::Text(s) => Value::Text(s.to_string()),
            DefaultValue::List(items) => Value::List(items.iter().map(|s| s.to_string()).collect()),
            DefaultValue::Null => Value::Null,
        }
    }
}

impl Key {
    pub fn default_value(&self) -> Value {
        self.default.value()
    }

    pub fn parse(&self, raw: &Yaml) -> Result<Value, String> {
        if raw.is_null() {
            return match self.default {
                DefaultValue::Null => Ok(Value::Null),
                _ => Err("null is not a value here".into()),
            };
        }
        match self.kind {
            Kind::Bool => raw
                .as_bool()
                .map(Value::Bool)
                .ok_or_else(|| "expected true or false".into()),
            Kind::Int => raw
                .as_i64()
                .map(Value::Int)
                .ok_or_else(|| "expected an integer".into()),
            Kind::Float => raw
                .as_f64()
                .map(Value::Float)
                .ok_or_else(|| "expected a number".into()),
            Kind::Text => raw
                .as_str()
                .map(|s| Value::Text(s.to_string()))
                .ok_or_else(|| "expected text".into()),
            Kind::List => {
                let seq = raw
                    .as_sequence()
                    .ok_or_else(|| "expected a list of text".to_string())?;
                let mut out = Vec::with_capacity(seq.len());
                for item in seq {
                    let s = item
                        .as_str()
                        .ok_or_else(|| "expected a list of text".to_string())?;
                    out.push(s.to_string());
                }
                Ok(Value::List(out))
            }
            Kind::BoolOrInt => {
                if let Some(b) = raw.as_bool() {
                    Ok(Value::BoolOrInt(BoolOrInt::Bool(b)))
                } else if let Some(i) = raw.as_i64() {
                    Ok(Value::BoolOrInt(BoolOrInt::Int(i)))
                } else {
                    Err("expected true/false or an integer".into())
                }
            }
        }
    }
}

impl Value {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(s) => Some(s),
            _ => None,
        }
    }

    pub fn as_int(&self) -> Option<i64> {
        match self {
            Value::Int(i) => Some(*i),
            Value::BoolOrInt(BoolOrInt::Int(i)) => Some(*i),
            _ => None,
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            _ => None,
        }
    }

    pub fn as_list(&self) -> Option<&[String]> {
        match self {
            Value::List(items) => Some(items),
            _ => None,
        }
    }

    pub fn to_json(&self) -> Json {
        match self {
            Value::Bool(b) => json!(b),
            Value::Int(i) => json!(i),
            Value::Float(f) => json!(f),
            Value::Text(s) => json!(s),
            Value::List(items) => json!(items),
            Value::BoolOrInt(BoolOrInt::Bool(b)) => json!(b),
            Value::BoolOrInt(BoolOrInt::Int(i)) => json!(i),
            Value::Null => Json::Null,
        }
    }
}
