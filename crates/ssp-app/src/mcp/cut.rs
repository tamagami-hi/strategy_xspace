use serde_json::{Map, Value, json};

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

pub fn list<'a>(body: &'a Value, field: &str) -> &'a [Value] {
    body.get(field)
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/mcp/cut.rs"]
mod tests;
