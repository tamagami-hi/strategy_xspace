use crate::backtest::matrix::source_kind;
use crate::spec::schema::schema;
use crate::spec::series::{Series, series};
use crate::spec::support::edited;
use crate::spec::validate::Validation;
use serde_json::{Value, json};

fn issue(validation: &Validation, code: &str, path: &str) -> bool {
    validation
        .issues
        .iter()
        .any(|issue| issue.code == code && issue.path == path)
}

fn written(validation: &Validation) -> Value {
    let document = validation.document.as_ref().unwrap_or_else(|| {
        panic!("{:?}", validation.issues);
    });
    serde_json::to_value(document).unwrap()
}

fn breakout() -> Value {
    json!({
        "type": "range_breakout", "kind": "intraday", "source": "spot",
        "range_start": "09:15:00", "range_end": "09:30:00",
        "breakout": "either", "buffer": { "type": "points", "value_paise": 500 },
        "on_high": { "open": ["ce_short"] }, "on_low": { "open": ["pe_short"] },
        "stop_loss_at_range": "opposite_end", "check_on": { "type": "ltp" }
    })
}

fn with_entry(entry: Value) -> Validation {
    edited(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:30:00", "12:00:00"] });
        doc["entry"] = entry;
    })
}

fn momentum() -> Value {
    json!({
        "type": "overall_momentum", "on": "combined_premium",
        "move": "points_down", "value_paise": 2_000
    })
}

fn broken(edit: impl FnOnce(&mut Value)) -> Validation {
    let mut entry = breakout();
    edit(&mut entry);
    with_entry(entry)
}

#[test]
fn an_overall_momentum_reads_and_writes_back_as_it_was_given() {
    assert_eq!(written(&with_entry(momentum()))["entry"], momentum());
    let up = with_entry(json!({
        "type": "overall_momentum", "on": "combined_premium",
        "move": "points_up", "value_paise": 1
    }));
    assert_eq!(written(&up)["entry"]["move"], "points_up");
}

#[test]
fn a_range_breakout_reads_and_writes_back_as_it_was_given() {
    assert_eq!(written(&with_entry(breakout()))["entry"], breakout());
    let mut other = breakout();
    other["source"] = json!({ "leg": "ce_short" });
    other["breakout"] = json!("high");
    other["buffer"] = json!({ "type": "pct", "value": 0.5 });
    other["stop_loss_at_range"] = Value::Null;
    other["on_low"] = json!({ "open": [] });
    assert_eq!(written(&with_entry(other.clone()))["entry"], other);
}

#[test]
fn a_future_source_reads_and_the_run_opens_the_matrix_for_it() {
    let validation = broken(|entry| entry["source"] = json!({ "future": "mid" }));
    assert_eq!(
        written(&validation)["entry"]["source"],
        json!({ "future": "mid" })
    );
    assert!(source_kind(&validation.document.unwrap()).is_some());
    assert!(source_kind(&with_entry(breakout()).document.unwrap()).is_none());
}

#[test]
fn a_waiting_entry_needs_a_range_of_seconds_to_wait_in() {
    for entry in [momentum(), breakout()] {
        let validation = edited(|doc| doc["entry"] = entry);
        assert!(
            issue(&validation, "E_ENTRY_WINDOW", "/entry"),
            "{:?}",
            validation.issues
        );
    }
}

#[test]
fn a_leg_s_momentum_beside_another_waiting_entry_is_two_entries() {
    for entry in [momentum(), breakout()] {
        let validation = edited(|doc| {
            doc["timing"]["entry"] = json!({ "between": ["09:30:00", "12:00:00"] });
            doc["legs"][0]["momentum"] = json!({ "type": "points_up", "value": 5 });
            doc["entry"] = entry;
        });
        assert!(
            issue(&validation, "E_ENTRY_KIND", "/legs/0/momentum"),
            "{:?}",
            validation.issues
        );
    }
}

#[test]
fn a_range_keeps_its_times_in_order_inside_the_session() {
    let upside_down = broken(|entry| entry["range_end"] = json!("09:15:00"));
    assert!(issue(&upside_down, "E_TIME_ORDER", "/entry/range_start"));
    let outside = broken(|entry| entry["range_start"] = json!("08:00:00"));
    assert!(issue(&outside, "E_TIME_ORDER", "/entry/range_start"));
    let early = edited(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "12:00:00"] });
        doc["entry"] = breakout();
    });
    assert!(
        issue(&early, "E_TIME_ORDER", "/timing/entry/between/0"),
        "{:?}",
        early.issues
    );
}

#[test]
fn a_range_drawn_on_earlier_days_may_trade_from_the_open() {
    let validation = edited(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "12:00:00"] });
        let mut entry = breakout();
        entry["kind"] = json!("btst");
        doc["entry"] = entry;
    });
    assert!(validation.valid(), "{:?}", validation.issues);
}

#[test]
fn only_a_positional_range_takes_range_days_and_it_needs_them() {
    let positional = broken(|entry| {
        entry["kind"] = json!("positional");
        entry["range_days"] = json!(3);
    });
    assert_eq!(written(&positional)["entry"]["range_days"], 3);
    let missing = broken(|entry| entry["kind"] = json!("positional"));
    assert!(issue(&missing, "E_TYPE", "/entry/range_days"));
    let extra = broken(|entry| entry["range_days"] = json!(3));
    assert!(issue(&extra, "E_TYPE", "/entry/range_days"));
}

#[test]
fn a_leg_source_cannot_span_days_and_every_id_named_is_a_leg() {
    let spanning = broken(|entry| {
        entry["kind"] = json!("btst");
        entry["source"] = json!({ "leg": "ce_short" });
    });
    assert!(issue(&spanning, "E_TYPE", "/entry/source"));
    let unknown = broken(|entry| entry["source"] = json!({ "leg": "nobody" }));
    assert!(issue(&unknown, "E_LEG_ID", "/entry/source/leg"));
    let opened = broken(|entry| entry["on_low"] = json!({ "open": ["nobody"] }));
    assert!(issue(&opened, "E_LEG_ID", "/entry/on_low/open/0"));
}

#[test]
fn a_side_that_counts_opens_a_leg_and_a_breakout_is_not_judged_on_a_touch() {
    let empty = broken(|entry| entry["on_high"] = json!({ "open": [] }));
    assert!(issue(&empty, "E_TYPE", "/entry/on_high/open"));
    let touch = broken(|entry| entry["check_on"] = json!({ "type": "touch" }));
    assert!(issue(&touch, "E_TYPE", "/entry/check_on"));
    let negative = broken(|entry| entry["buffer"] = json!({ "type": "pct", "value": -1 }));
    assert!(issue(&negative, "E_TYPE", "/entry/buffer/value"));
}

#[test]
fn a_parameter_stands_for_a_range_time_a_buffer_and_a_momentum() {
    let validation = edited(|doc| {
        doc["parameters"]["until"] = json!({ "value": "09:30:00" });
        doc["parameters"]["room"] = json!({ "value": 500 });
        doc["timing"]["entry"] = json!({ "between": ["09:30:00", "12:00:00"] });
        let mut entry = breakout();
        entry["range_end"] = json!({ "param": "until" });
        entry["buffer"] = json!({ "type": "points", "value_paise": { "param": "room" } });
        doc["entry"] = entry;
    });
    assert!(validation.valid(), "{:?}", validation.issues);
}

#[test]
fn a_candle_close_on_a_breakout_shows_in_the_series() {
    let validation = broken(|entry| {
        entry["check_on"] = json!({ "type": "candle_close", "timeframe": "5m" });
    });
    let found = series(&validation.document.unwrap());
    assert!(
        found.iter().any(|one| matches!(one, Series::Bars(_))),
        "{found:?}"
    );
}

#[test]
fn the_schema_lists_every_entry() {
    let schema = schema();
    let variants = schema["$defs"]["Entry"]["oneOf"].as_array().unwrap();
    let tags: Vec<&str> = variants
        .iter()
        .map(|variant| variant["properties"]["type"]["const"].as_str().unwrap())
        .collect();
    assert_eq!(
        tags,
        [
            "at_time",
            "overall_momentum",
            "range_breakout",
            "condition",
            "condition_sides"
        ]
    );
}
