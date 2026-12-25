use crate::backtest::ohlc_support::{
    FRIDAY, LOWEST_STRIKE, OhlcBench, THURSDAY, WEDNESDAY, candles, leg, moved_lowest_strike,
    nifty_without_lowest_strike, ohlc_fields, put_credit, run_week,
};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::candles::support::copied;
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use crate::spec::document::Document;
use serde_json::json;
use std::path::Path;
use tempfile::TempDir;
use time::Date;

struct Ran {
    fills: Vec<Fill>,
    trades: Vec<Trade>,
    days: Vec<DailyRow>,
    events: Vec<Event>,
    net_known: bool,
    left_out: u32,
}

fn week_without_thursday_s_strike() -> TempDir {
    let root = copied(&run_week());
    moved_lowest_strike(root.path(), THURSDAY);
    root
}

fn overnight_call() -> Document {
    let mut json = put_credit();
    json["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:16:00" });
    json["timing"] = json!({
        "entry": { "at": "10:05:00" }, "exit_time": null, "no_reentry_after": null
    });
    json["filters"]["weekdays"] = json!(["wed", "fri"]);
    let call = json!({ "type": "option", "side": "CE" });
    let at_the_money = json!({ "type": "strike_type", "selection": "ATM" });
    json["legs"] = json!([leg("ce_short", call, "sell", at_the_money)]);
    read_only(&json)
}

fn ran(root: &Path, from: Date) -> Ran {
    let run = candles(root, PathOrder::Adverse);
    let document = overnight_call();
    let (folder, summary) = OhlcBench::new().run(&document, ohlc_fields(from, FRIDAY), &run);
    let summary = summary.unwrap();
    let at = |name: &str| folder.path().join(name);
    let known = [&summary.metrics.gross_pnl, &summary.metrics.win_rate];
    Ran {
        fills: read_table(&at(FILLS_FILE)).unwrap(),
        trades: read_table(&at(TRADES_FILE)).unwrap(),
        days: read_table(&at(DAILY_FILE)).unwrap(),
        events: read_table(&at(EVENTS_FILE)).unwrap(),
        net_known: known.iter().all(|figure| figure.value.is_some()),
        left_out: summary.days_total - summary.days_traded,
    }
}

fn later(fills: &[Fill]) -> Vec<(i64, i64, u16, i64, FillReason)> {
    let kept = fills.iter().filter(|fill| fill.date == FRIDAY);
    kept.map(|f| (f.ts, f.decision_ts, f.leg, f.fill_price, f.reason))
        .collect()
}

#[test]
fn a_candle_day_that_lacks_the_held_strike_leaves_out_its_own_cycle_alone() {
    let root = week_without_thursday_s_strike();
    let whole = ran(root.path(), WEDNESDAY);
    let after = ran(root.path(), FRIDAY);
    let lost: Vec<Date> = whole
        .days
        .iter()
        .filter(|day| day.is_lost())
        .map(|day| day.date)
        .collect();
    assert_eq!(lost, [WEDNESDAY, THURSDAY]);
    assert_eq!(whole.left_out, 2);
    assert_eq!(i64::from(whole.fills[0].key.strike_paise()), LOWEST_STRIKE);
    assert_eq!(whole.days[2..], after.days[..]);
    assert_eq!(later(&whole.fills), later(&after.fills));
    let unpriced: Vec<u16> = whole
        .trades
        .iter()
        .filter(|trade| trade.exit_price.is_none())
        .map(|trade| trade.leg)
        .collect();
    assert_eq!(unpriced, [0]);
    assert!(whole.net_known);
}

#[test]
fn on_candles_the_overall_stop_fires_in_the_cycle_after_an_unpriced_exit() {
    let root = week_without_thursday_s_strike();
    let whole = ran(root.path(), WEDNESDAY);
    let stops = |ran: &Ran| -> Vec<(i64, String)> {
        let stops = ran.events.iter().filter(|e| e.kind == "overall_stop");
        stops.map(|e| (e.ts, e.detail.clone())).collect()
    };
    let found = stops(&whole);
    assert_eq!(found.len(), 1);
    assert_eq!(found, stops(&ran(root.path(), FRIDAY)));
    let stopped = whole
        .fills
        .iter()
        .filter(|fill| fill.reason == FillReason::OverallSl);
    assert!(stopped.map(|fill| fill.date).all(|date| date == FRIDAY));
    assert_eq!(whole.days[2].status, DayStatus::Traded);
}

#[test]
fn a_day_a_filter_would_have_removed_missed_no_entry() {
    let root = week_without_thursday_s_strike();
    let whole = ran(root.path(), WEDNESDAY);
    assert!(
        whole
            .events
            .iter()
            .all(|event| event.kind != "entry_missed")
    );
}

#[test]
fn a_held_candle_day_without_its_leg_s_candles_is_left_out_and_the_next_one_counts_from_the_last() {
    let mut json = put_credit();
    json["strategy_type"] = json!({
        "type": "positional", "entry_dte": 6, "exit_dte": 4, "exit_at": "09:16:00"
    });
    json["timing"] = json!({
        "entry": { "at": "10:05:00" }, "exit_time": null, "no_reentry_after": null
    });
    json["overall_risk"] = serde_json::Value::Null;
    let call = json!({ "type": "option", "side": "CE" });
    let strike = json!({ "type": "exact_strike", "strike_paise": LOWEST_STRIKE });
    json["legs"] = json!([leg("ce_short", call, "sell", strike)]);
    let document = read_only(&json);
    let root = copied(&run_week());
    nifty_without_lowest_strike(root.path(), THURSDAY, 0..375);
    let run = candles(root.path(), PathOrder::Adverse);
    let (folder, summary) = OhlcBench::new().run(&document, ohlc_fields(WEDNESDAY, FRIDAY), &run);
    let summary = summary.unwrap();
    assert!(summary.metrics.net_pnl.value.is_some());
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    let trades: Vec<Trade> = read_table(&folder.path().join(TRADES_FILE)).unwrap();
    let gross: Vec<Option<i64>> = days.iter().map(|day| day.gross_pnl).collect();
    let whole = trades[0].gross_pnl.unwrap();
    let marked = gross[0].unwrap();
    assert_eq!(gross, [Some(marked), None, Some(whole - marked)]);
    assert!(days[1].is_lost() && trades.len() == 1);
    let named: Vec<(Date, &str)> = summary
        .left_out
        .iter()
        .map(|out| (out.date, out.detail.as_str()))
        .collect();
    let detail =
        "no price that day for a position held over it, its gain or loss is counted on 2026-07-31";
    assert_eq!(named, [(THURSDAY, detail)]);
}
