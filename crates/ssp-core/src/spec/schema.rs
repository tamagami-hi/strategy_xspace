use super::document::Document;
use super::read::{Empty, Unbuilt};
use super::read_document::{DOCUMENT_UNBUILT, OVERALL_RISK_UNBUILT};
use super::read_filters::FILTERS_UNBUILT;
use super::read_filters::MAX_DTE;
use super::read_legs::{LEG_UNBUILT, RISK_UNBUILT, SETTINGS_UNBUILT};
use schemars::Schema;
use serde_json::{Map, Value, json};

pub const OPTIONAL_KEYS: [&str; 1] = ["origin"];

pub fn schema() -> Value {
    let mut schema = schemars::schema_for!(Document).to_value();
    require_present(&mut schema);
    schema
}

fn unbuilt_property(entry: &Unbuilt) -> Value {
    let description = format!("built in {}; null until then", entry.milestone);
    match entry.empty {
        Empty::Null => json!({ "type": "null", "description": description }),
        Empty::List => json!({ "type": "array", "maxItems": 0, "description": description }),
        Empty::NoLazyLegs => json!({
            "anyOf": [
                { "type": "null" },
                {
                    "type": "object",
                    "properties": { "open_lazy": { "type": "array", "maxItems": 0 } },
                    "additionalProperties": false
                }
            ],
            "description": description
        }),
    }
}

fn add_unbuilt(schema: &mut Schema, entries: &[Unbuilt]) {
    let Some(properties) = schema.get_mut("properties").and_then(Value::as_object_mut) else {
        return;
    };
    for entry in entries {
        properties.insert(entry.key.to_string(), unbuilt_property(entry));
    }
}

pub fn document_unbuilt(schema: &mut Schema) {
    add_unbuilt(schema, &DOCUMENT_UNBUILT);
}

pub fn filters_unbuilt(schema: &mut Schema) {
    add_unbuilt(schema, &FILTERS_UNBUILT);
}

pub fn leg_unbuilt(schema: &mut Schema) {
    add_unbuilt(schema, &LEG_UNBUILT);
}

pub fn leg_risk_unbuilt(schema: &mut Schema) {
    add_unbuilt(schema, &RISK_UNBUILT);
}

pub fn leg_settings_unbuilt(schema: &mut Schema) {
    add_unbuilt(schema, &SETTINGS_UNBUILT);
}

pub fn overall_risk_unbuilt(schema: &mut Schema) {
    add_unbuilt(schema, &OVERALL_RISK_UNBUILT);
}

pub fn holding_ranges(schema: &mut Schema) {
    let Some(variants) = schema.get_mut("oneOf").and_then(Value::as_array_mut) else {
        return;
    };
    for variant in variants {
        let Some(properties) = variant.get_mut("properties").and_then(Value::as_object_mut) else {
            continue;
        };
        for name in ["entry_dte", "exit_dte"] {
            if let Some(property) = properties.get_mut(name).and_then(Value::as_object_mut) {
                property.insert("minimum".to_string(), json!(0));
                property.insert("maximum".to_string(), json!(MAX_DTE));
            }
        }
    }
}

fn unbuilt_keys() -> Vec<&'static str> {
    [
        &DOCUMENT_UNBUILT[..],
        &FILTERS_UNBUILT,
        &LEG_UNBUILT,
        &RISK_UNBUILT,
        &SETTINGS_UNBUILT,
        &OVERALL_RISK_UNBUILT,
    ]
    .concat()
    .iter()
    .map(|entry| entry.key)
    .collect()
}

fn require_present(value: &mut Value) {
    let optional = unbuilt_keys();
    walk(value, &mut |object| {
        let Some(Value::Object(properties)) = object.get("properties") else {
            return;
        };
        let required: Vec<Value> = properties
            .keys()
            .filter(|key| {
                !optional.contains(&key.as_str()) && !OPTIONAL_KEYS.contains(&key.as_str())
            })
            .map(|key| Value::from(key.as_str()))
            .collect();
        object.insert("required".to_string(), Value::Array(required));
    });
}

fn walk(value: &mut Value, visit: &mut impl FnMut(&mut Map<String, Value>)) {
    match value {
        Value::Object(object) => {
            visit(object);
            for child in object.values_mut() {
                walk(child, visit);
            }
        }
        Value::Array(items) => {
            for item in items {
                walk(item, visit);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/schema.rs"]
mod tests;
