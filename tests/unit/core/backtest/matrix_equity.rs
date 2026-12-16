use super::support::*;
use crate::backtest::input::{Accepted, RunError};
use crate::backtest::record::RunRecord;
use crate::backtest::support::{files_in, read_only};
use crate::costs::units::{NANO, ceil_div};
use crate::metrics::report::DTE_NOT_APPLIED;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{Fill, FillReason, Side};
use crate::results::json::read_json;
use crate::results::table::read_table;
use crate::results::view::{ViewDay, ViewTrade};
use crate::spec::document::Document;
use crate::tables::InstrumentKind;
use serde_json::{Value, json};
use tempfile::TempDir;

pub(super) fn equity(change: impl FnOnce(&mut Value)) -> Document {
    let mut json = serde_json::to_value(document(true, "current")).unwrap();
    json["legs"][0]["instrument"] = json!({ "type": "equity" });
    json["legs"][0]["lots"] = json!(3);
    change(&mut json);
    read_only(&json)
}

fn events(folder: &TempDir) -> Vec<Event> {
    read_table(&folder.path().join(EVENTS_FILE)).unwrap()
}

#[test]
fn an_equity_leg_trades_lots_times_its_row_on_the_cash_session() {
    let bench = Bench::with_equity("regular");
    let (folder, result) = bench.run(&equity(|_| {}), FIRST);
    let summary = result.unwrap();
    let (fills, trades, days) = rows(&folder);
    let seen: Vec<_> = fills
        .iter()
        .map(|fill| (fill.side, fill.fill_price, fill.quantity, fill.lot_size))
        .collect();
    assert_eq!(
        seen,
        [(Side::Sell, 20_010, 15, 5), (Side::Buy, 20_032, 15, 5)]
    );
    assert_eq!(trades[0].gross_pnl, Some((20_010 - 20_032) * 15));
    assert_eq!(trades[0].expiry, None);
    assert_eq!(days[0].charges, Some(601));
    assert_eq!(days[0].dte_nearest, Some(26));
    let sessions: Vec<_> = summary.rows.sessions.iter().copied().collect();
    assert_eq!(sessions, [701]);
    let lots: Vec<_> = summary.rows.lot_sizes.iter().copied().collect();
    assert_eq!(lots, [301]);
}

#[test]
fn the_archive_s_stock_lot_is_compared_and_the_table_s_is_traded() {
    let bench = Bench::with_equity("regular");
    let (folder, result) = bench.run(&equity(|_| {}), FIRST);
    result.unwrap();
    let found = events(&folder)
        .into_iter()
        .find(|event| event.kind == "lot_disagreement")
        .unwrap();
    let detail: Value = serde_json::from_str(&found.detail).unwrap();
    assert_eq!(
        (detail["table"].as_i64(), detail["archive"].as_i64()),
        (Some(5), Some(1))
    );
    assert_eq!(detail["row"].as_i64(), Some(301));
}

#[test]
fn a_held_equity_is_delivery_and_exits_at_the_next_session() {
    let bench = Bench::with_equity("regular");
    let held = equity(|doc| {
        doc["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:15:04" });
        doc["timing"]["exit_time"] = Value::Null;
    });
    let (folder, result) = bench.run(&held, NEXT);
    result.unwrap();
    let (fills, trades, days) = rows(&folder);
    let seen: Vec<_> = fills[..2]
        .iter()
        .map(|fill| (fill.date, fill.side, fill.fill_price, fill.reason))
        .collect();
    assert_eq!(
        seen,
        [
            (FIRST, Side::Sell, 20_010, FillReason::Entry),
            (NEXT, Side::Buy, 20_032, FillReason::TimeExit),
        ]
    );
    assert_eq!(trades[0].gross_pnl, Some((20_010 - 20_032) * 15));
    let charged: Vec<_> = days.iter().map(|day| day.charges).collect();
    assert_eq!(charged, [Some(601), Some(601)]);
}

#[test]
fn a_btst_equity_stopped_out_the_same_day_pays_intraday_and_its_views_agree() {
    let bench = Bench::with_equity("regular");
    let stopped = equity(|doc| {
        doc["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:15:04" });
        doc["timing"]["exit_time"] = Value::Null;
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "points", "value_paise": 5 });
        doc["slippage"]["pct_of_premium"] = Value::Null;
    });
    let (folder, result) = bench.run(&stopped, NEXT);
    result.unwrap();
    let (fills, trades, days) = rows(&folder);
    let seen: Vec<_> = fills
        .iter()
        .map(|fill| (fill.date, fill.side, fill.reason))
        .collect();
    assert_eq!(
        seen[..2],
        [
            (FIRST, Side::Sell, FillReason::Entry),
            (FIRST, Side::Buy, FillReason::StopLoss),
        ]
    );
    let at_a_tenth_of_a_percent = |fill: &Fill| {
        let turnover = i128::from(fill.fill_price) * i128::from(fill.quantity);
        turnover * 1_000_000
    };
    for fill in &fills[..2] {
        assert_eq!(
            fill.charges.exchange_txn,
            Some(at_a_tenth_of_a_percent(fill))
        );
    }
    let both: i128 = fills[..2].iter().map(at_a_tenth_of_a_percent).sum();
    assert_eq!(trades[0].charges, Some(both));
    let paise = ceil_div(both, NANO) as i64;
    assert_eq!(days[0].charges, Some(paise));
    let view: Vec<ViewDay> =
        read_table(&folder.path().join("analysis/base/view/daily.parquet")).unwrap();
    assert_eq!(view[0].day.charges, Some(paise));
    let kept: Vec<ViewTrade> =
        read_table(&folder.path().join("analysis/base/view/trades.parquet")).unwrap();
    assert_eq!(kept[0].trade.charges, Some(both));
}

#[test]
fn a_run_with_no_equity_lot_row_is_refused_naming_it_before_anything_is_written() {
    let mut bench = Bench::with_equity("regular");
    bench.lots.retain(|row| row.id != 301);
    let (folder, result) = bench.run(&equity(|_| {}), FIRST);
    assert!(files_in(folder.path()).is_empty());
    let Err(RunError::NotBacktestable(reasons)) = result else {
        panic!("{result:?}");
    };
    assert_eq!(reasons[0].code, "no_lot_size");
}

#[test]
fn an_accepted_dte_filter_on_an_equity_is_not_applied_and_the_run_says_so() {
    let bench = Bench::with_equity("regular");
    let filtered = equity(|doc| doc["filters"]["dte"] = json!([1]));
    let accepted = Accepted {
        dte_filter_not_applied: true,
    };
    let (folder, result) = bench.run_accepting(&filtered, FIRST, accepted);
    let summary = result.unwrap();
    assert!(
        summary
            .metrics
            .labels
            .contains(&DTE_NOT_APPLIED.to_string())
    );
    assert!(
        events(&folder)
            .iter()
            .any(|event| event.kind == "filter_not_applied")
    );
    let view: Vec<ViewDay> =
        read_table(&folder.path().join("analysis/base/view/daily.parquet")).unwrap();
    assert!(view[0].kept);
    let (fills, _, _) = rows(&folder);
    assert_eq!(fills.len(), 2);
    let record: RunRecord = read_json(&folder.path().join("run.json")).unwrap();
    assert_eq!(record.document["filters"]["dte"], json!([1]));
}

#[test]
fn a_future_and_an_equity_on_one_stock_take_one_dte_and_their_own_charges() {
    let bench = Bench::with_equity("regular");
    let both = equity(|doc| {
        let mut future = doc["legs"][0].clone();
        future["id"] = json!("fut_long");
        future["instrument"] = json!({ "type": "future", "slot": "current" });
        future["action"] = json!("buy");
        future["lots"] = json!(1);
        doc["legs"].as_array_mut().unwrap().push(future);
    });
    let (folder, result) = bench.run(&both, FIRST);
    result.unwrap();
    let (fills, _, days) = rows(&folder);
    let seen: Vec<_> = fills
        .iter()
        .map(|fill| (fill.leg, fill.side, fill.fill_price, fill.quantity))
        .collect();
    assert_eq!(
        seen,
        [
            (0, Side::Sell, 20_010, 15),
            (1, Side::Buy, 30_012, 200),
            (0, Side::Buy, 20_032, 15),
            (1, Side::Sell, 30_030, 200),
        ]
    );
    assert_eq!(days[0].dte_nearest, Some(26));
    assert_eq!(days[0].charges, Some(601 + 36_026));
    let view: Vec<ViewDay> =
        read_table(&folder.path().join("analysis/base/view/daily.parquet")).unwrap();
    assert_eq!(view[0].day.charges, Some(601 + 36_026));
}

fn held(change: impl FnOnce(&mut Value)) -> Document {
    equity(|doc| {
        doc["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:15:04" });
        doc["timing"]["exit_time"] = Value::Null;
        change(doc);
    })
}

fn no_delivery_rows() -> Bench {
    let mut bench = Bench::with_equity("regular");
    bench
        .charges
        .retain(|row| row.instrument_kind != InstrumentKind::EquityDelivery);
    bench
}

#[test]
fn a_held_equity_with_no_delivery_rows_is_refused_naming_them_before_anything_is_written() {
    let bench = no_delivery_rows();
    let (folder, result) = bench.run(&held(|_| {}), NEXT);
    let Err(RunError::NotBacktestable(reasons)) = result else {
        panic!("{result:?}");
    };
    assert_eq!(reasons.len(), 1);
    assert_eq!(reasons[0].code, "no_charge_rate");
    assert_eq!(reasons[0].fields["kind"], "equity_delivery");
    assert!(files_in(folder.path()).is_empty());
}

#[test]
fn an_intraday_equity_needs_no_delivery_rows() {
    let bench = no_delivery_rows();
    let (_, result) = bench.run(&equity(|_| {}), FIRST);
    result.unwrap();
}
