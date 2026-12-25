use super::support::*;
use crate::backtest::ohlc_stock_support::{equity, future, option};
use crate::backtest::splits::reads_derivatives;
use crate::backtest::trials::trial_document;
use crate::spec::issue::Issue;
use crate::spec::validate::validate;
use crate::spec::values::ParamValue;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const PARAM: &str = "swept";

fn swept(values: &[Value], edit: impl FnOnce(&mut Value)) -> Value {
    let mut document = intraday("TECHM", json!([equity()]));
    document["parameters"] =
        json!({ PARAM: { "value": values[0], "sweep": { "values": values } } });
    edit(&mut document);
    document
}

fn by_param() -> Value {
    json!({ "param": PARAM })
}

fn breaking_out_of(source: Value) -> Value {
    json!({
        "type": "range_breakout", "kind": "intraday", "source": source,
        "range_start": "09:15:00", "range_end": "09:20:00",
        "breakout": "high", "buffer": { "type": "points", "value_paise": 10 },
        "on_high": { "open": [] }, "on_low": { "open": [] },
        "stop_loss_at_range": null, "check_on": { "type": "ltp" }
    })
}

#[test]
fn no_parameter_may_stand_where_a_strategy_says_what_it_trades_or_reads() {
    let texts = [json!("spot"), json!("future")];
    let refused = |edit: &dyn Fn(&mut Value), at: &str| {
        let read = validate(&swept(&texts, edit).to_string());
        let named = |issue: &&Issue| !issue.is_warning() && issue.path.starts_with(at);
        assert!(
            read.issues.iter().any(|issue| named(&issue)),
            "{at}: {:?}",
            read.issues
        );
    };
    refused(&|it| it["underlying"]["symbol"] = by_param(), "/underlying");
    refused(&|it| it["underlying"] = by_param(), "/underlying");
    refused(&|it| it["legs"] = by_param(), "/legs");
    refused(&|it| it["legs"][0] = by_param(), "/legs/0");
    refused(
        &|it| it["legs"][0]["instrument"] = by_param(),
        "/legs/0/instrument",
    );
    let kind = |it: &mut Value| it["legs"][0]["instrument"]["type"] = by_param();
    refused(&kind, "/legs/0/instrument");
    let source = |it: &mut Value| it["entry"] = breaking_out_of(by_param());
    refused(&source, "/entry/source");
    let text = |it: &mut Value| {
        it["entry"] = json!({ "type": "condition", "expr": by_param(), "max_entries": 1 });
    };
    refused(&text, "/entry/expr");
}

fn reads_of(document: &Value, values: &[Value]) -> Vec<bool> {
    let read = validate(&document.to_string());
    let given = read.document.unwrap_or_else(|| panic!("{:?}", read.issues));
    let each = values.iter().map(|value| {
        let value = match value {
            Value::String(text) => ParamValue::Text(text.clone()),
            number => ParamValue::Number(number.to_string()),
        };
        let picked = BTreeMap::from([(PARAM.to_string(), value)]);
        reads_derivatives(&trial_document(&given, &picked).unwrap())
    });
    each.collect()
}

#[test]
fn the_trials_of_a_sweep_all_read_the_futures_or_none_does() {
    let slots = [json!("current"), json!("mid"), json!("far")];
    let on_a_slot = swept(&slots, |it| {
        it["legs"] = json!([future()]);
        it["legs"][0]["instrument"]["slot"] = by_param();
    });
    assert_eq!(reads_of(&on_a_slot, &slots), [true; 3]);
    let out_of_a_slot = swept(&slots, |it| {
        it["entry"] = breaking_out_of(json!({ "future": by_param() }));
        it["entry"]["on_high"]["open"] = json!([it["legs"][0]["id"]]);
        it["timing"]["entry"] = json!({ "between": ["09:21:00", "14:00:00"] });
    });
    assert_eq!(reads_of(&out_of_a_slot, &slots), [true; 3]);
    let sides = [json!("CE"), json!("PE")];
    let on_a_side = swept(&sides, |it| {
        it["legs"] = json!([option("ce", "CE", "sell")]);
        it["legs"][0]["instrument"]["side"] = by_param();
    });
    assert_eq!(reads_of(&on_a_side, &sides), [true; 2]);
    let numbers = [json!(0), json!(1), json!(5)];
    for (text, reads) in [
        ("spot > param(\"swept\")", false),
        (
            "param(\"swept\") > 0 and future(\"current\") > 1 or spot > 1",
            true,
        ),
        ("param(\"swept\") > 0 and vix > 1 or spot > 1", false),
    ] {
        let document = swept(&numbers, |it| {
            it["timing"]["entry"] = json!({ "between": ["09:16:00", "14:00:00"] });
            it["entry"] = json!({ "type": "condition", "expr": text, "max_entries": 1 });
        });
        assert_eq!(reads_of(&document, &numbers), [reads; 3], "{text}");
    }
}
