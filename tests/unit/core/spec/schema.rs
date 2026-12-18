use super::*;
use crate::spec::read_document::DOCUMENT_KEYS;
use crate::spec::read_legs::LEG_KEYS;
use std::collections::BTreeSet;

fn keys(object: &Value) -> BTreeSet<String> {
    object["properties"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .collect()
}

fn definition<'a>(schema: &'a Value, name: &str) -> &'a Value {
    &schema["$defs"][name]
}

#[test]
fn the_document_s_schema_lists_every_key_the_reader_knows_and_refuses_others() {
    let schema = schema();
    let mut expected: BTreeSet<String> = DOCUMENT_KEYS.iter().map(|key| key.to_string()).collect();
    expected.extend(["lazy_legs", "overall_reentry", "exit_conditions"].map(String::from));
    assert_eq!(keys(&schema), expected);
    assert_eq!(schema["additionalProperties"], Value::Bool(false));
    let required: BTreeSet<String> = schema["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key.as_str().unwrap().to_string())
        .collect();
    let mut known: BTreeSet<String> = DOCUMENT_KEYS.iter().map(|key| key.to_string()).collect();
    for optional in [
        "ruin_level",
        "dte_basis",
        "lazy_legs",
        "overall_reentry",
        "unfilled_entry_cancel_seconds",
        "one_at_a_time",
    ] {
        known.remove(optional);
    }
    assert_eq!(required, known);
}

#[test]
fn a_leg_s_schema_lists_its_keys_with_its_lazy_events() {
    let schema = schema();
    let leg = definition(&schema, "Leg");
    let expected: BTreeSet<String> = LEG_KEYS.iter().map(|key| key.to_string()).collect();
    assert_eq!(keys(leg), expected);
    let risk = definition(&schema, "LegRisk");
    assert_eq!(
        keys(risk),
        [
            "check_on",
            "lock_and_trail",
            "stop_loss",
            "target",
            "timed_trailing",
            "trailing"
        ]
        .map(String::from)
        .into()
    );
    let required: BTreeSet<&str> = risk["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key.as_str().unwrap())
        .collect();
    assert_eq!(required, ["check_on", "stop_loss", "target"].into());
    assert!(definition(&schema, "Trailing")["properties"]["x"].is_object());
}

#[test]
fn values_are_described_as_the_reader_reads_them() {
    let schema = schema();
    assert_eq!(
        definition(&schema, "Selection")["anyOf"][0]["enum"]
            .as_array()
            .unwrap()
            .len(),
        41
    );
    assert_eq!(definition(&schema, "Percent")["type"], "number");
    assert_eq!(
        definition(&schema, "Clock")["pattern"],
        "^[0-2][0-9]:[0-5][0-9]:[0-5][0-9]$"
    );
    let vix = definition(&schema, "VixFilter");
    let required: Vec<&str> = vix["required"]
        .as_array()
        .unwrap()
        .iter()
        .map(|key| key.as_str().unwrap())
        .collect();
    assert_eq!(required, ["at", "op", "value_x100"]);
    let text = serde_json::to_string(&schema).unwrap();
    assert!(text.contains(r#""param""#));
}

#[test]
fn strategy_types_describe_both_holds_with_required_fields_and_bounded_dtes() {
    let schema = schema();
    let variants = definition(&schema, "StrategyType")["oneOf"].as_array();
    assert_eq!(variants.map(Vec::len), Some(3));
    let variants = variants.unwrap();
    let btst = variants
        .iter()
        .find(|variant| variant["properties"]["type"]["const"] == "btst")
        .unwrap();
    assert_eq!(
        keys(btst),
        ["type", "exit_next_day_at"].map(String::from).into()
    );
    assert_eq!(btst["additionalProperties"], false);
    let positional = variants
        .iter()
        .find(|variant| variant["properties"]["type"]["const"] == "positional")
        .unwrap();
    assert_eq!(
        keys(positional),
        ["type", "entry_dte", "exit_dte", "exit_at"]
            .map(String::from)
            .into()
    );
    for key in ["entry_dte", "exit_dte"] {
        assert_eq!(positional["properties"][key]["minimum"], 0);
        assert_eq!(positional["properties"][key]["maximum"], 40);
    }
    assert_eq!(positional["required"].as_array().unwrap().len(), 4);
}

fn tags(definition: &Value) -> BTreeSet<String> {
    definition["oneOf"]
        .as_array()
        .unwrap()
        .iter()
        .map(|variant| {
            let tag = &variant["properties"]["type"];
            let named = tag.get("const").or_else(|| tag["enum"].get(0));
            named.and_then(Value::as_str).unwrap().to_string()
        })
        .collect()
}

#[test]
fn a_leg_s_stop_and_target_list_every_level_type_the_reader_knows() {
    let schema = schema();
    let expected: BTreeSet<String> = crate::spec::read_risk::LEVEL_TYPES
        .iter()
        .map(|tag| tag.to_string())
        .collect();
    assert_eq!(tags(definition(&schema, "LegLevel")), expected);
    assert!(expected.contains("underlying") && expected.contains("delta"));
    let steps = tags(definition(&schema, "TrailStep"));
    assert_eq!(
        steps,
        ["pct", "points", "underlying"].map(String::from).into()
    );
}
