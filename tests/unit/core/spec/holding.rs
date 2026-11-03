use crate::spec::document::Document;
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::support::{edited, found};
use crate::spec::validate::Validation;
use serde_json::{Value, json};

fn hold(kind: Value, edit: impl FnOnce(&mut Value)) -> Validation {
    edited(|doc| {
        doc["strategy_type"] = kind;
        doc["timing"]["exit_time"] = Value::Null;
        edit(doc);
    })
}

fn btst() -> Value {
    json!({ "type": "btst", "exit_next_day_at": "09:20:00" })
}

fn positional(entry: Value, exit: Value, at: &str) -> Value {
    json!({ "type": "positional", "entry_dte": entry, "exit_dte": exit, "exit_at": at })
}

fn strategy_type(document: &Document) -> Value {
    serde_json::to_value(&document.strategy_type).unwrap()
}

#[test]
fn btst_and_positional_fields_read_and_serialize_without_changing_schema_1() {
    for kind in [btst(), positional(json!(4), json!(0), "15:15:00")] {
        let validation = hold(kind.clone(), |_| {});
        assert!(validation.valid(), "{:?}", validation.issues);
        let document = validation.document.unwrap();
        assert_eq!(strategy_type(&document), kind);
        assert_eq!(document.timing.exit_time, None);
        assert_eq!(document.schema_version, 1);
    }
}

#[test]
fn holding_fields_are_required_and_unknown_fields_are_not_silently_dropped() {
    let missing = hold(json!({ "type": "btst" }), |_| {});
    assert!(found(&missing, "E_TYPE", "/strategy_type/exit_next_day_at"));
    let extra = hold(
        json!({ "type": "btst", "exit_next_day_at": "09:20:00", "exit_time": "09:30:00" }),
        |_| {},
    );
    assert!(found(&extra, "E_UNKNOWN_FIELD", "/strategy_type/exit_time"));
    let missing = hold(
        json!({ "type": "positional", "entry_dte": 4, "exit_at": "15:15:00" }),
        |_| {},
    );
    assert!(found(&missing, "E_TYPE", "/strategy_type/exit_dte"));
}

#[test]
fn a_hold_has_no_intraday_exit_and_its_own_exit_time_is_inside_the_session() {
    let nonnull = hold(btst(), |doc| doc["timing"]["exit_time"] = json!("15:15:00"));
    assert!(found(&nonnull, "E_TIME_ORDER", "/timing/exit_time"));
    let outside = hold(
        json!({ "type": "btst", "exit_next_day_at": "15:30:00" }),
        |_| {},
    );
    assert!(found(
        &outside,
        "E_TIME_ORDER",
        "/strategy_type/exit_next_day_at"
    ));
    let earlier = hold(
        json!({ "type": "btst", "exit_next_day_at": "09:15:00" }),
        |_| {},
    );
    assert!(earlier.valid(), "{:?}", earlier.issues);
    let outside = hold(positional(json!(4), json!(1), "09:10:00"), |_| {});
    assert!(found(&outside, "E_TIME_ORDER", "/strategy_type/exit_at"));
    let same = hold(positional(json!(1), json!(1), "09:20:00"), |_| {});
    assert!(found(&same, "E_TIME_ORDER", "/timing/entry/at"));
    let overnight = hold(positional(json!(4), json!(1), "09:15:00"), |_| {});
    assert!(overnight.valid(), "{:?}", overnight.issues);
}

#[test]
fn positional_dtes_are_exact_whole_numbers_from_zero_to_forty_in_descending_order() {
    for bad in [json!(-1), json!(41), json!(3.5), json!("4")] {
        let validation = hold(positional(bad, json!(0), "15:15:00"), |_| {});
        assert!(found(&validation, "E_DTE", "/strategy_type/entry_dte"));
    }
    let reversed = hold(positional(json!(0), json!(1), "15:15:00"), |_| {});
    assert!(found(&reversed, "E_DTE", "/strategy_type/entry_dte"));
    let bad_exit = hold(positional(json!(40), json!(41), "15:15:00"), |_| {});
    assert!(found(&bad_exit, "E_DTE", "/strategy_type/exit_dte"));
    let edge = hold(positional(json!(40), json!(0), "15:15:00"), |_| {});
    assert!(edge.valid(), "{:?}", edge.issues);
}

#[test]
fn holding_dte_and_clock_parameters_resolve_and_invalid_uses_are_reported() {
    let given = positional(
        json!({ "param": "in_dte" }),
        json!({ "param": "out_dte" }),
        "15:15:00",
    );
    let validation = hold(given, |doc| {
        doc["strategy_type"]["exit_at"] = json!({ "param": "exit_at" });
        doc["parameters"]["in_dte"] = json!({ "value": 4, "sweep": { "values": [4, 5, 6] } });
        doc["parameters"]["out_dte"] = json!({ "value": 0, "sweep": null });
        doc["parameters"]["exit_at"] = json!({ "value": "15:15:00", "sweep": null });
    });
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    let resolved = resolve(&document, &defaults(&document.parameters));
    assert!(resolved.is_some());
    assert_eq!(
        strategy_type(&resolved.unwrap()),
        positional(json!(4), json!(0), "15:15:00")
    );
    let unknown = hold(
        json!({ "type": "btst", "exit_next_day_at": { "param": "missing" } }),
        |_| {},
    );
    assert!(found(
        &unknown,
        "E_PARAM_UNKNOWN",
        "/strategy_type/exit_next_day_at"
    ));
    let wrong = hold(
        json!({ "type": "btst", "exit_next_day_at": { "param": "sl_pct" } }),
        |_| {},
    );
    assert!(found(&wrong, "E_PARAM_TYPE", "/parameters/sl_pct"));
}

#[test]
fn options_warn_when_the_scheduled_hold_can_reach_expiry() {
    let any = hold(btst(), |_| {});
    assert!(found(&any, "W_ONE_EXPIRY", "/strategy_type"));
    assert!(any.valid());
    let before = hold(btst(), |doc| doc["filters"]["dte"] = json!([1, 4]));
    assert!(!found(&before, "W_ONE_EXPIRY", "/strategy_type"));
    let expiry = hold(positional(json!(4), json!(0), "15:15:00"), |_| {});
    assert!(found(&expiry, "W_ONE_EXPIRY", "/strategy_type"));
    let before = hold(positional(json!(4), json!(1), "15:15:00"), |_| {});
    assert!(!found(&before, "W_ONE_EXPIRY", "/strategy_type"));
}

#[test]
fn usual_expiry_weekends_are_warnings_not_a_rewritten_dte_or_guessed_calendar() {
    let nifty = hold(positional(json!(3), json!(2), "15:15:00"), |_| {});
    assert!(found(
        &nifty,
        "W_DTE_NO_SESSION",
        "/strategy_type/entry_dte"
    ));
    assert!(found(&nifty, "W_DTE_NO_SESSION", "/strategy_type/exit_dte"));
    assert!(nifty.valid());
    let sensex = hold(positional(json!(4), json!(1), "15:15:00"), |doc| {
        doc["underlying"]["name"] = json!("SENSEX")
    });
    assert!(found(
        &sensex,
        "W_DTE_NO_SESSION",
        "/strategy_type/entry_dte"
    ));
    assert!(!found(
        &sensex,
        "W_DTE_NO_SESSION",
        "/strategy_type/exit_dte"
    ));
    let unknown = hold(positional(json!(3), json!(2), "15:15:00"), |doc| {
        doc["underlying"]["name"] = json!("NIFTYNXT50")
    });
    assert!(
        !unknown
            .issues
            .iter()
            .any(|issue| issue.code == "W_DTE_NO_SESSION")
    );
}

#[test]
fn a_typed_hold_keeps_an_incomplete_run_unknown_and_refuses_unsupported_data_modes() {
    use crate::backtest::input::RunError;
    use crate::backtest::support::{Bench, fields, files_in};
    use crate::results::fills::{FILLS_FILE, Fill};
    use crate::results::table::read_table;
    use crate::results::trades::{TRADES_FILE, Trade};
    use crate::spec::series::DataMode;
    use time::macros::date;
    let validation = hold(btst(), |_| {});
    assert!(validation.valid(), "{:?}", validation.issues);
    let bench = Bench::holds("steady");
    let document = validation.document.unwrap();
    let range = fields(date!(2026 - 10 - 23), date!(2026 - 10 - 23));
    let (folder, result) = bench.run(&document, range);
    assert!(result.is_ok(), "{result:?}");
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let trades: Vec<Trade> = read_table(&folder.path().join(TRADES_FILE)).unwrap();
    assert_eq!(fills.len(), 2);
    assert!(fills.iter().all(|fill| fill.opens));
    assert_eq!(trades.len(), 2);
    assert!(
        trades
            .iter()
            .all(|trade| trade.exit_price.is_none() && trade.gross_pnl.is_none())
    );
    let (folder, result) = bench.run(
        &document,
        crate::backtest::input::RunFields {
            data_mode: DataMode::Ohlc,
            bar_timeframe: Some(crate::spec::series::BarTimeframe::M1),
            ..range
        },
    );
    assert!(
        matches!(result, Err(RunError::Unsupported(ref why)) if why.contains("BAR-4")),
        "{result:?}"
    );
    assert!(files_in(folder.path()).is_empty());
}
