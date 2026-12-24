use crate::spec::support::{codes, example_a, found};
use crate::spec::validate::validate;
use serde_json::{Value, json};

const CODE: &str = "E_STOCK_OPTION";
const READS: [&str; 11] = [
    "option(\"atm\", \"CE\") > 0",
    "option(\"strike:3000\", \"PE\").oi > 0",
    "bar(option(\"strike:3000\", \"PE\"), \"1m\").close > 0",
    "oi_change(option(\"atm\", \"CE\"), \"day_open\") > 0",
    "straddle(\"atm\") > 0",
    "spot > straddle_vwap(\"atm\")",
    "atm_iv > 0",
    "iv(option(\"atm\", \"CE\")) > 0",
    "delta(option(\"atm\", \"CE\")) > 0",
    "pcr(\"oi\", \"all\", 1) > 1",
    "iv_rank(5) > 50",
];

fn stock(instrument: Value) -> Value {
    let mut json = example_a();
    json["underlying"] = json!({ "type": "stock", "symbol": "M&M" });
    json["legs"].as_array_mut().unwrap().truncate(1);
    json["parameters"] = json!({});
    json["filters"]["dte"] = Value::Null;
    json["overall_risk"] = Value::Null;
    let leg = &mut json["legs"][0];
    if instrument["type"] != "option" {
        leg["strike"] = Value::Null;
    }
    leg["instrument"] = instrument;
    leg["risk"]["stop_loss"] = Value::Null;
    leg["reentry"] = Value::Null;
    json["timing"]["entry"] = json!({ "between": ["09:20:00", "14:20:00"] });
    json
}

fn entering(instrument: Value, expr: &str) -> Value {
    let mut json = stock(instrument);
    json["entry"] = json!({ "type": "condition", "expr": expr, "max_entries": 1 });
    json
}

fn refused_at(json: &Value) -> Vec<String> {
    let validation = validate(&json.to_string());
    let refused = codes(&validation).into_iter();
    refused
        .filter(|(code, _)| code == CODE)
        .map(|(_, path)| path)
        .collect()
}

#[test]
fn a_stock_strategy_with_no_option_leg_is_refused_wherever_it_reads_an_option_chain() {
    for instrument in [
        json!({ "type": "future", "slot": "current" }),
        json!({ "type": "equity" }),
    ] {
        for expr in READS {
            let json = entering(instrument.clone(), expr);
            assert_eq!(refused_at(&json), ["/entry/expr"], "{expr}");
            assert!(validate(&json.to_string()).document.is_none());
        }
    }
    let mut json = stock(json!({ "type": "equity" }));
    json["exit_conditions"] = json!([{ "exit": "all", "expr": "atm_iv > 0" }]);
    json["legs"][0]["risk"]["stop_loss"] =
        json!({ "type": "expr_at_entry", "expr": "straddle(\"atm\")", "as": "points" });
    assert_eq!(
        refused_at(&json),
        ["/exit_conditions/0/expr", "/legs/0/risk/stop_loss/expr"]
    );
}

#[test]
fn the_refusal_says_what_was_read_and_why_the_strategy_cannot() {
    let json = entering(json!({ "type": "equity" }), READS[0]);
    let validation = validate(&json.to_string());
    let issue = validation.issues.iter().find(|issue| issue.code == CODE);
    assert_eq!(
        issue.unwrap().message,
        "it reads an option chain (an option, a straddle, their IV or a put-call ratio), which a stock strategy (M&M) with no option leg does not open"
    );
}

#[test]
fn an_option_leg_an_index_or_an_expression_on_the_stock_itself_is_taken() {
    let option = json!({ "type": "option", "side": "PE" });
    for expr in READS {
        assert!(
            refused_at(&entering(option.clone(), expr)).is_empty(),
            "{expr}"
        );
        let mut index = entering(json!({ "type": "future", "slot": "current" }), expr);
        index["underlying"] = json!({ "type": "index", "name": "NIFTY" });
        assert!(refused_at(&index).is_empty(), "{expr}");
    }
    let mut lazy = entering(json!({ "type": "equity" }), READS[0]);
    let mut hedge = stock(option)["legs"][0].clone();
    hedge["id"] = json!("hedge");
    lazy["lazy_legs"] = json!([hedge]);
    lazy["legs"][0]["on_stop_loss"] = json!({ "open_lazy": ["hedge"] });
    assert!(refused_at(&lazy).is_empty());
    for expr in [
        "spot > 1",
        "vix > 1",
        "future(\"current\") > 1",
        "vwap(bar(spot, \"1m\")) > 1",
    ] {
        let json = entering(json!({ "type": "equity" }), expr);
        let validation = validate(&json.to_string());
        assert!(!found(&validation, CODE, "/entry/expr"), "{expr}");
        assert!(validation.document.is_some(), "{:?}", validation.issues);
    }
}
