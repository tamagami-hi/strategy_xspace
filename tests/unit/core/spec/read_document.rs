use super::*;
use crate::spec::document::{
    Action, CheckOn, Instrument, LegLevel, OptionSide, Reentry, ReentryKind, ReentryOn, Selection,
    SquareOff, StrikeRule, Sweep,
};
use crate::spec::json::parse;
use crate::spec::read_params::defaults;
use crate::spec::support::{EXAMPLE_A, codes, edited, found};
use crate::spec::values::ParamValue;
use crate::spec::values::{Clock, ParamOr, Percent};
use serde_json::json;
use time::macros::time;

fn read(text: &str) -> (Option<Document>, Reader) {
    let mut reader = Reader::default();
    let document = document(&mut reader, &parse(text).unwrap());
    (document, reader)
}

#[test]
fn example_a_reads_to_its_values_exactly() {
    let (document, reader) = read(EXAMPLE_A);
    assert!(reader.issues.is_empty(), "{:?}", reader.issues);
    let document = document.unwrap();
    assert_eq!(
        document.underlying,
        Underlying::Index {
            name: "NIFTY".to_string()
        }
    );
    assert_eq!(document.session.start, Clock(time!(09:15:00)));
    assert_eq!(
        document.timing.entry,
        EntryTime::At(ParamOr::Literal(Clock(time!(09:20:00))))
    );
    assert_eq!(
        document.timing.exit_time,
        Some(ParamOr::Literal(Clock(time!(15:15:00))))
    );
    assert_eq!(document.filters.dte, Some(vec![0, 1, 2, 3, 4, 5, 6]));
    assert_eq!(
        document.slippage.pct_of_premium,
        Some(ParamOr::Literal(Percent(5_000_000)))
    );
    let parameter = &document.parameters["sl_pct"];
    assert_eq!(parameter.value, ParamValue::Number("25".to_string()));
    assert_eq!(
        parameter.sweep,
        Some(Sweep::Range {
            from: ParamValue::Number("15".to_string()),
            to: ParamValue::Number("40".to_string()),
            step: ParamValue::Number("5".to_string()),
        })
    );
    let leg = &document.legs[1];
    assert_eq!(leg.id, "pe_short");
    assert_eq!(
        leg.instrument,
        Instrument::Option {
            side: OptionSide::Pe
        }
    );
    assert_eq!(leg.action, Action::Sell);
    assert_eq!(leg.lots, ParamOr::Literal(1));
    assert_eq!(
        leg.strike,
        StrikeRule::StrikeType {
            selection: Selection::Atm
        }
    );
    assert_eq!(
        leg.risk.stop_loss,
        Some(LegLevel::Pct {
            value: ParamOr::Param("sl_pct".to_string())
        })
    );
    assert_eq!(leg.risk.check_on, CheckOn::Ltp);
    assert_eq!(
        leg.reentry,
        Some(Reentry {
            on: ReentryOn::StopLoss,
            kind: ReentryKind::ReCost,
            max_count: ParamOr::Literal(1),
        })
    );
    assert_eq!(document.leg_settings.square_off, SquareOff::Partial);
    assert_eq!(
        document.overall_risk.unwrap().stop_loss,
        Some(OverallLevel::Mtm {
            value_paise: ParamOr::Literal(-600_000)
        })
    );
    assert_eq!(reader.uses.len(), 2);
}

#[test]
fn another_schema_version_is_refused() {
    let validation = edited(|doc| doc["schema_version"] = json!(2));
    assert!(found(&validation, "E_SCHEMA_VERSION", "/schema_version"));
    assert_eq!(
        validation.issues[0].message,
        "schema_version 2 is not supported; this release reads 1"
    );
}

#[test]
fn a_document_carrying_an_id_a_version_or_an_owner_is_refused() {
    let validation = edited(|doc| {
        doc["id"] = json!("0190f3a2");
        doc["version"] = json!(3);
        doc["owner"] = json!("u1");
    });
    assert_eq!(
        codes(&validation),
        [
            ("E_UNKNOWN_FIELD".to_string(), "/id".to_string()),
            ("E_UNKNOWN_FIELD".to_string(), "/owner".to_string()),
            ("E_UNKNOWN_FIELD".to_string(), "/version".to_string()),
        ]
    );
    assert!(validation.document.is_none());
}

#[test]
fn every_structural_error_comes_back_at_once() {
    let validation = edited(|doc| {
        doc["kind"] = json!("code");
        doc["session"]["end"] = json!("15:30");
        doc["legs"][0]["lots"] = json!(0);
        doc["slippage"]["pct_of_premium"] = json!(0.12345678);
        doc["selection_price"] = json!("close");
        doc.as_object_mut().unwrap().remove("on_unresolved_leg");
    });
    assert_eq!(
        codes(&validation),
        [
            ("E_TYPE".to_string(), "/kind".to_string()),
            ("E_TYPE".to_string(), "/session/end".to_string()),
            ("E_TYPE".to_string(), "/selection_price".to_string()),
            ("E_TYPE".to_string(), "/on_unresolved_leg".to_string()),
            ("E_TYPE".to_string(), "/legs/0/lots".to_string()),
            ("E_TYPE".to_string(), "/slippage/pct_of_premium".to_string()),
        ]
    );
}

#[test]
fn features_built_later_are_refused_naming_their_milestone() {
    let validation = edited(|doc| {
        doc["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:20:00" });
        doc["entry"] = json!({ "type": "condition", "expr": "spot > 25000", "max_entries": 1 });
        doc["lazy_legs"] = json!([{}]);
        doc["overall_reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 });
        doc["overall_risk"]["trailing"] = json!({ "x_paise": 1, "y_paise": 1 });
        doc["overall_risk"]["stop_loss"] = json!({ "type": "premium_pct", "value": 60 });
    });
    let messages: Vec<&str> = validation
        .issues
        .iter()
        .map(|i| i.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "lazy_legs is built in B5; leave it empty",
            "overall_reentry is built in B5; leave it empty",
            "btst is built in B4",
            "trailing is built in B5; leave it empty",
            "premium_pct is built in B5",
            "condition is built in B5",
        ]
    );
    assert!(validation.issues.iter().all(|issue| issue.code == "E_TYPE"));
}

#[test]
fn a_malformed_index_name_or_an_empty_symbol_is_refused() {
    let lower = edited(|doc| doc["underlying"]["name"] = json!("nifty"));
    assert!(found(&lower, "E_TYPE", "/underlying/name"));
    let stock = edited(|doc| doc["underlying"] = json!({ "type": "stock", "symbol": "" }));
    assert!(found(&stock, "E_TYPE", "/underlying/symbol"));
    let fine = edited(|doc| doc["underlying"] = json!({ "type": "index", "name": "NIFTYNXT50" }));
    assert!(fine.valid(), "{:?}", fine.issues);
}

#[test]
fn a_between_entry_and_time_parameters_read() {
    let validation = edited(|doc| {
        doc["parameters"]["entry_time"] = json!({
            "value": "09:20:00", "sweep": { "values": ["09:20:00", "09:30:00", "09:45:00"] }
        });
        doc["timing"]["entry"] = json!({ "between": [{ "param": "entry_time" }, "10:30:00"] });
    });
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    assert_eq!(
        document.timing.entry,
        EntryTime::Between([
            ParamOr::Param("entry_time".to_string()),
            ParamOr::Literal(Clock(time!(10:30:00))),
        ])
    );
    let both = edited(|doc| doc["timing"]["entry"] = json!({ "at": "09:20:00", "between": [] }));
    assert!(found(&both, "E_TYPE", "/timing/entry"));
    let three = edited(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "09:30:00", "09:40:00"] })
    });
    assert!(found(&three, "E_TYPE", "/timing/entry/between"));
}

#[test]
fn a_sweep_is_either_values_or_a_range() {
    let both = edited(|doc| {
        doc["parameters"]["sl_pct"]["sweep"] =
            json!({ "values": [10], "from": 1, "to": 2, "step": 1 });
    });
    assert!(found(&both, "E_SWEEP", "/parameters/sl_pct/sweep"));
    let missing =
        edited(|doc| doc["parameters"]["sl_pct"]["sweep"] = json!({ "from": 1, "to": 2 }));
    assert!(found(&missing, "E_TYPE", "/parameters/sl_pct/sweep/step"));
    let none = edited(|doc| doc["parameters"]["sl_pct"]["sweep"] = json!(null));
    assert!(none.valid());
    let defaults = defaults(&none.document.unwrap().parameters);
    assert_eq!(defaults["sl_pct"], ParamValue::Number("25".to_string()));
}
