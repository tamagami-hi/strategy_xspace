use crate::mcp::call::MOST_BYTES;
use serde_json::{Map, Value, json};

pub const FIRST_FEW: usize = 5;

pub fn columns(rows: &[Value]) -> Value {
    let mut names: Vec<String> = Vec::new();
    for row in rows {
        if let Value::Object(object) = row {
            for key in object.keys() {
                if !names.contains(key) {
                    names.push(key.clone());
                }
            }
        }
    }
    let table: Vec<Value> = rows
        .iter()
        .map(|row| {
            Value::Array(
                names
                    .iter()
                    .map(|name| row.get(name).cloned().unwrap_or(Value::Null))
                    .collect(),
            )
        })
        .collect();
    json!({"columns": names, "rows": table})
}

fn date_of(entry: &Value) -> Option<&str> {
    match entry {
        Value::String(date) => Some(date),
        Value::Object(object) => object.get("date").and_then(Value::as_str),
        _ => None,
    }
}

pub fn between(entries: &[Value], from: &str, to: &str) -> (Vec<Value>, Value) {
    let kept: Vec<Value> = entries
        .iter()
        .filter(|entry| date_of(entry).is_some_and(|date| from <= date && date <= to))
        .cloned()
        .collect();
    let count = json!({"kept": kept.len(), "of": entries.len()});
    (kept, count)
}

pub fn first(few: usize, in_range: &[Value], of: usize) -> (Vec<Value>, Value) {
    let kept: Vec<Value> = in_range.iter().take(few).cloned().collect();
    let count = json!({"kept": kept.len(), "in_range": in_range.len(), "of": of});
    (kept, count)
}

pub fn first_few_that_fit(shown: impl Fn(usize) -> Value) -> Value {
    let answer = shown(FIRST_FEW);
    match answer.to_string().len() <= MOST_BYTES {
        true => answer,
        false => shown(0),
    }
}

pub fn between_keys(entries: &Map<String, Value>, from: &str, to: &str) -> (Value, Value) {
    let kept: Map<String, Value> = entries
        .iter()
        .filter(|(date, _)| from <= date.as_str() && date.as_str() <= to)
        .map(|(date, value)| (date.clone(), value.clone()))
        .collect();
    let count = json!({"kept": kept.len(), "of": entries.len()});
    (Value::Object(kept), count)
}

pub fn counted(value: &Value) -> Value {
    match value {
        Value::Array(list) => json!({"count": list.len()}),
        Value::Object(object) => json!({"count": object.len()}),
        Value::Null => Value::Null,
        _ => json!({"count": 1}),
    }
}

pub fn only(value: &Value, names: &[&str]) -> Value {
    match value {
        Value::Object(object) => Value::Object(
            object
                .iter()
                .filter(|(name, _)| names.contains(&name.as_str()))
                .map(|(name, value)| (name.clone(), value.clone()))
                .collect(),
        ),
        other => other.clone(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub kept: Vec<Value>,
    pub total: usize,
    pub next_offset: Option<usize>,
}

pub fn step(rows: &[Value], offset: Option<u32>, limit: u32) -> Step {
    let offset = offset.unwrap_or(0) as usize;
    let kept: Vec<Value> = rows
        .iter()
        .skip(offset)
        .take(limit as usize)
        .cloned()
        .collect();
    let end = offset.saturating_add(kept.len());
    Step {
        kept,
        total: rows.len(),
        next_offset: (end < rows.len()).then_some(end),
    }
}

pub fn list<'a>(body: &'a Value, field: &str) -> &'a [Value] {
    body.get(field)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/cut.rs"]
mod tests;
