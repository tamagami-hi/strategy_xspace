use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::support::edited;
use serde_json::{Value, json};

#[test]
fn a_resolved_document_serializes_in_the_document_s_own_shape() {
    let document = edited(|_| {}).document.unwrap();
    let resolved = resolve(&document, &defaults(&document.parameters)).unwrap();
    let value: Value = serde_json::to_value(&resolved).unwrap();
    assert_eq!(value["schema_version"], 1);
    assert_eq!(value["kind"], "builder");
    assert_eq!(
        value["underlying"],
        json!({ "type": "index", "name": "NIFTY" })
    );
    assert_eq!(value["strategy_type"], json!({ "type": "intraday" }));
    assert_eq!(value["timing"]["entry"], json!({ "at": "09:20:00" }));
    assert_eq!(
        value["legs"][0]["risk"]["stop_loss"],
        json!({ "type": "pct", "value": 25 })
    );
    assert_eq!(
        value["legs"][0]["strike"],
        json!({ "type": "strike_type", "selection": "ATM" })
    );
    assert_eq!(
        value["legs"][1]["instrument"],
        json!({ "type": "option", "side": "PE" })
    );
    assert_eq!(
        value["legs"][0]["reentry"],
        json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 })
    );
    assert_eq!(
        value["overall_risk"]["stop_loss"],
        json!({ "type": "mtm", "value_paise": -600000 })
    );
    assert_eq!(value["slippage"]["pct_of_premium"], json!(0.5));
    assert_eq!(
        value["parameters"]["sl_pct"]["sweep"],
        json!({ "from": 15, "to": 40, "step": 5 })
    );
    assert_eq!(value["filters"]["excluded_dates"], Value::Null);
    assert_eq!(value["entry"], json!({ "type": "at_time" }));
}
