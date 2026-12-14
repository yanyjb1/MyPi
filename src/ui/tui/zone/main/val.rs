// Uniform field reads over wire and memo JSON values.

use serde_json::Value;

pub(crate) trait Val {
    fn opt_str(&self, key: &str) -> Option<&str>;
    fn str(&self, key: &str) -> &str {
        self.opt_str(key).unwrap_or_default()
    }
    fn u64(&self, key: &str) -> Option<u64>;
    fn i64(&self, key: &str) -> Option<i64>;
    fn f64(&self, key: &str) -> Option<f64>;
    fn bool(&self, key: &str) -> bool;
    fn opt_arr(&self, key: &str) -> Option<&[Value]>;
    fn arr(&self, key: &str) -> &[Value] {
        self.opt_arr(key).unwrap_or(&[])
    }
    fn scalar(&self, key: &str) -> Option<String>;
    fn as_scalar(&self) -> Option<String>;
}

impl Val for Value {
    fn opt_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(Value::as_str)
    }

    fn u64(&self, key: &str) -> Option<u64> {
        self.get(key).and_then(Value::as_u64)
    }

    fn i64(&self, key: &str) -> Option<i64> {
        self.get(key).and_then(Value::as_i64)
    }

    fn f64(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(Value::as_f64)
    }

    fn bool(&self, key: &str) -> bool {
        self.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    fn opt_arr(&self, key: &str) -> Option<&[Value]> {
        self.get(key).and_then(Value::as_array).map(Vec::as_slice)
    }

    fn scalar(&self, key: &str) -> Option<String> {
        self.get(key).and_then(Val::as_scalar)
    }

    fn as_scalar(&self) -> Option<String> {
        Some(match self {
            Value::Null => return None,
            Value::String(text) => text.clone(),
            other => other.to_string(),
        })
    }
}
