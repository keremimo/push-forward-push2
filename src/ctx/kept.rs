//! What is kept until the next start: names and values, one JSON object. Each page and pad mode has names of its own.

use serde_json::{Map, Value};

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kept(Map<String, Value>);

impl Kept {
    pub fn new(saved: &Value) -> Self {
        Self(saved.as_object().cloned().unwrap_or_default())
    }

    /// 0 if it is not there or odd. At most 100 000: no sum of it can go over the end.
    pub fn number(&self, name: &str) -> usize {
        self.0.get(name).and_then(Value::as_u64).map_or(0, |n| n.min(100_000) as usize)
    }

    pub fn text(&self, name: &str) -> &str {
        self.0.get(name).and_then(Value::as_str).unwrap_or_default()
    }

    pub fn is(&self, name: &str) -> bool {
        self.0.get(name).and_then(Value::as_bool).unwrap_or_default()
    }

    /// Null: forget it.
    pub fn set(&mut self, name: &str, v: impl Into<Value>) {
        match v.into() {
            Value::Null => _ = self.0.remove(name),
            v => _ = self.0.insert(name.into(), v),
        }
    }

    pub fn json(&self) -> Value {
        Value::Object(self.0.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn odd_values_are_as_none() {
        let k = Kept::new(&json!({"a": -1, "b": "x", "c": u64::MAX, "d": 1.5, "e": 7}));
        assert_eq!(["a", "b", "c", "d", "e", "f"].map(|n| k.number(n)), [0, 0, 100_000, 0, 7, 0]);
        assert_eq!((k.text("b"), k.text("e"), k.text("f")), ("x", "", ""));
        assert_eq!(Kept::new(&json!([])), Kept::default());
    }

    #[test]
    fn null_takes_it_out() {
        let mut k = Kept::new(&json!({"other": [1]}));
        k.set("a", 3);
        k.set("b", "x");
        k.set("b", Value::Null);
        assert_eq!(k.json(), json!({"other": [1], "a": 3}));
    }
}
