use super::support::*;
use crate::backtest::input::{Accepted, RunError};
use crate::backtest::support::read_only;
use crate::results::fills::{FillReason, Side};
use crate::results::table::read_table;
use crate::results::view::ViewDay;
use crate::spec::document::Document;
use serde_json::{Value, json};

fn edited(stock: bool, slot: &str, change: impl FnOnce(&mut Value)) -> Document {
    let mut json = serde_json::to_value(document(stock, slot)).unwrap();
    change(&mut json);
    read_only(&json)
}

#[test]
fn a_matrix_day_s_dte_is_the_nearest_expiry_in_its_file_whichever_slot_is_held() {
    let bench = Bench::new("regular");
    for (stock, slot) in [(false, "current"), (false, "far"), (true, "mid")] {
        let (folder, result) = bench.run(&document(stock, slot), NEXT);
        result.unwrap();
        let (_, _, days) = rows(&folder);
        let dte: Vec<_> = days.iter().map(|day| day.dte_nearest).collect();
        assert_eq!(dte, [Some(26), Some(25)], "{slot}");
    }
}

#[test]
fn a_dte_filter_on_a_future_keeps_the_days_of_that_number() {
    let bench = Bench::new("regular");
    let filtered = edited(false, "far", |doc| doc["filters"]["dte"] = json!([25]));
    let (folder, result) = bench.run(&filtered, NEXT);
    result.unwrap();
    let view: Vec<ViewDay> =
        read_table(&folder.path().join("analysis/base/view/daily.parquet")).unwrap();
    let kept: Vec<_> = view.iter().map(|day| (day.day.date, day.kept)).collect();
    assert_eq!(kept, [(FIRST, false), (NEXT, true)]);
    assert_eq!(view[0].removed_by.as_deref(), Some("dte"));
}

#[test]
fn a_positional_future_counts_its_days_on_the_nearest_expiry_not_its_own() {
    let bench = Bench::new("regular");
    let held = edited(false, "mid", |doc| {
        doc["strategy_type"] =
            json!({ "type": "positional", "entry_dte": 26, "exit_dte": 25, "exit_at": "09:15:04" });
        doc["timing"]["exit_time"] = Value::Null;
    });
    let (folder, result) = bench.run(&held, NEXT);
    result.unwrap();
    let (fills, trades, _) = rows(&folder);
    let seen: Vec<_> = fills
        .iter()
        .map(|fill| (fill.side, fill.fill_price, fill.reason))
        .collect();
    assert_eq!(
        seen,
        [
            (Side::Sell, 11_010, FillReason::Entry),
            (Side::Buy, 11_032, FillReason::TimeExit),
        ]
    );
    assert_eq!(trades[0].dte, Some(61));
}

fn equity_with_a_dte_filter() -> Document {
    edited(true, "current", |doc| {
        doc["legs"][0]["instrument"] = json!({ "type": "equity" });
        doc["filters"]["dte"] = json!([26]);
    })
}

#[test]
fn a_dte_filter_on_an_equity_only_strategy_asks_the_caller_before_anything_is_written() {
    let bench = Bench::new("regular");
    let (folder, result) = bench.run(&equity_with_a_dte_filter(), FIRST);
    let Err(RunError::Invalid(issues)) = result else {
        panic!("{result:?}");
    };
    let codes: Vec<_> = issues.iter().map(|issue| issue.code.to_string()).collect();
    assert_eq!(codes, ["W_DTE_NO_EXPIRY"]);
    assert_eq!(issues[0].path, "/filters/dte");
    assert!(std::fs::read_dir(folder.path()).unwrap().next().is_none());
}

#[test]
fn an_accepted_dte_filter_no_longer_stops_the_run_at_that_check() {
    let bench = Bench::new("regular");
    let accepted = Accepted {
        dte_filter_not_applied: true,
    };
    let (_, result) = bench.run_accepting(&equity_with_a_dte_filter(), FIRST, accepted);
    assert!(
        matches!(result, Err(RunError::Unsupported(ref text)) if text.contains("SIM-8")),
        "{result:?}"
    );
}
