use super::document::Document;
use super::read_filters::MAX_DTE;
use schemars::Schema;
use serde_json::{Map, Value, json};

const CHOICES: [&str; 17] = [
    "Action",
    "BreakevenMode",
    "BreakoutKind",
    "BreakoutSide",
    "DecisionBars",
    "Direction",
    "DteBasis",
    "FutureSlot",
    "HybridMode",
    "MomentumMove",
    "OnUnresolvedLeg",
    "OneAtATimePick",
    "OptionSide",
    "ReentryOn",
    "Selection",
    "SelectionPrice",
    "SquareOff",
];
pub const OPTIONAL_KEYS: [&str; 23] = [
    "origin",
    "unfilled_entry_cancel_seconds",
    "max_deviation_paise",
    "min_premium_paise",
    "books",
    "ruin_level",
    "dte_basis",
    "scaling_factor",
    "trail_distance_paise",
    "trailing",
    "timed_trailing",
    "lock_and_trail",
    "trail_to_breakeven",
    "daily_limits",
    "hybrid_stop_loss",
    "on_stop_loss",
    "on_target",
    "lazy_legs",
    "overall_reentry",
    "range_days",
    "regimes",
    "one_at_a_time",
    "decide_on_bars",
];

pub fn schema() -> Value {
    let mut schema = schemars::schema_for!(Document).to_value();
    require_present(&mut schema);
    allow_parameters(&mut schema);
    let required = &mut schema["$defs"]["OverallRisk"]["required"];
    if let Some(keys) = required.as_array_mut() {
        keys.retain(|key| key != "target");
    }
    let required = &mut schema["$defs"]["EntrySide"]["required"];
    if let Some(keys) = required.as_array_mut() {
        keys.retain(|key| key == "expr" || key == "open");
    }
    schema
}

fn allow_parameters(schema: &mut Value) {
    let param = json!({
        "type": "object",
        "properties": { "param": { "type": "string" } },
        "required": ["param"],
        "additionalProperties": false
    });
    for name in CHOICES {
        let definition = &mut schema["$defs"][name];
        if !definition.is_null() {
            *definition = json!({ "anyOf": [definition.take(), param] });
        }
    }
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

fn require_present(value: &mut Value) {
    walk(value, &mut |object| {
        let Some(Value::Object(properties)) = object.get("properties") else {
            return;
        };
        let required: Vec<Value> = properties
            .keys()
            .filter(|key| !OPTIONAL_KEYS.contains(&key.as_str()))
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
