#[path = "holds/settlement_answers.rs"]
mod answers;
#[path = "holds/candle.rs"]
mod candle;
#[path = "holds/first_trade.rs"]
mod first_trade;
#[path = "holds/gaps.rs"]
mod gaps;
#[path = "holds/golden.rs"]
mod golden_holds;
#[path = "holds/next_day.rs"]
mod next_day;
#[path = "holds/re_entered_vix.rs"]
mod re_entered_vix;
#[path = "holds/risk.rs"]
mod risk;
#[path = "holds/sessions.rs"]
mod sessions;
#[path = "holds/settlement.rs"]
mod settlement;
#[path = "holds/support.rs"]
pub(super) mod support;
#[path = "holds/unmarked.rs"]
mod unmarked;
#[path = "holds/unmarked_traded.rs"]
mod unmarked_traded;
#[path = "holds/unmarked_view.rs"]
mod unmarked_view;
#[path = "holds/unpriced.rs"]
mod unpriced;
#[path = "holds/unpriced_analyses.rs"]
mod unpriced_analyses;
#[path = "holds/unpriced_cycles.rs"]
mod unpriced_cycles;
#[path = "holds/unpriced_legs.rs"]
mod unpriced_legs;
#[path = "holds/unpriced_said.rs"]
mod unpriced_said;
#[path = "holds/unpriced_support.rs"]
mod unpriced_support;
#[path = "holds/unpriced_underlying.rs"]
mod unpriced_underlying;
#[path = "holds/unpriced_view.rs"]
mod unpriced_view;

use self::support::*;
use crate::backtest::support::{Bench, fields};
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::fills::FillReason;
use crate::results::table::read_table;
use crate::results::view::ViewDay;
use serde_json::{Value, json};
use time::macros::time;

#[test]
fn btst_holds_friday_to_the_next_archived_session_not_the_next_calendar_date() {
    let out = simulate("steady", &btst(), FIRST, NEXT);
    assert_eq!(
        fills(&out),
        [
            (
                ms(FIRST, time!(09:20:01)),
                ms(FIRST, time!(09:20)),
                10_000,
                FillReason::Entry
            ),
            (
                ms(NEXT, time!(09:16:01)),
                ms(NEXT, time!(09:16)),
                8_210,
                FillReason::TimeExit
            ),
        ]
    );
    assert_eq!(gross(&out), [Some(65_000), Some(51_350)]);
    assert_eq!(
        out.days.iter().map(|day| day.net_pnl).collect::<Vec<_>>(),
        [Some(63_000), Some(49_350)]
    );
    assert_eq!(
        out.days.iter().map(|day| day.status).collect::<Vec<_>>(),
        [DayStatus::Traded; 2]
    );
    let trade = &out.trades[0];
    assert_eq!(
        (trade.entry_date, trade.entry_fill_id, trade.exit_fill_id),
        (FIRST, 1, Some(2))
    );
    assert_eq!(trade.holding_seconds, Some(258_960));
    assert_eq!(trade.gross_pnl, Some(116_350));
    assert_eq!(out.equity.last().unwrap().equity, 116_350);
}

#[test]
fn positional_entry_dte_and_exit_dte_use_the_held_expiry_without_daily_restarts() {
    let out = simulate("steady", &positional(4, 1, "09:16:00"), FIRST, LAST);
    assert_eq!(out.fills.len(), 2);
    assert_eq!(out.fills[1].ts, ms(NEXT, time!(09:16:01)));
    assert_eq!(gross(&out), [Some(65_000), Some(51_350), Some(0)]);
    assert_eq!(out.days[2].status, DayStatus::NoTrade);
    assert_eq!(out.trades[0].dte, Some(4));
    assert_eq!(out.trades[0].expiry, Some(LAST));
}

#[test]
fn a_missing_target_dte_exits_at_its_clock_on_the_last_archived_session_before_it() {
    let out = simulate("steady", &positional(4, 2, "09:25:00"), FIRST, LAST);
    assert_eq!(out.fills.len(), 2);
    assert_eq!(out.fills[1].ts, ms(FIRST, time!(09:25:01)));
    assert_eq!(out.fills[1].fill_price, 8_520);
    assert_eq!(gross(&out), [Some(96_200), Some(0), Some(0)]);
}

#[test]
fn a_calendar_fallback_exit_before_the_entry_clock_never_opens_a_late_position() {
    let out = simulate("steady", &positional(4, 2, "09:15:00"), FIRST, LAST);
    assert!(out.fills.is_empty());
    assert!(out.trades.is_empty());
    assert_eq!(gross(&out), [Some(0); 3]);
    assert!(
        out.events
            .iter()
            .any(|event| event.kind == "entry_after_holding_exit")
    );
}

#[test]
fn an_entry_dte_with_no_archived_session_never_enters_that_cycle() {
    let out = simulate("steady", &positional(3, 1, "09:25:00"), FIRST, LAST);
    assert!(out.fills.is_empty());
    assert!(out.trades.is_empty());
    assert_eq!(gross(&out), [Some(0); 3]);
}

#[test]
fn the_base_view_keeps_a_carried_exit_day_and_does_not_reapply_entry_filters() {
    let bench = Bench::holds("steady");
    let (folder, result) = bench.run(&btst(), fields(FIRST, NEXT));
    assert!(result.is_ok(), "{result:?}");
    assert_eq!(result.unwrap().days_traded, 2);
    let raw: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    let view: Vec<ViewDay> =
        read_table(&folder.path().join("analysis/base/view/daily.parquet")).unwrap();
    assert_eq!(
        raw.iter().map(|day| day.net_pnl).collect::<Vec<_>>(),
        [Some(63_000), Some(49_350)]
    );
    assert_eq!(
        view.iter().map(|day| day.day.net_pnl).collect::<Vec<_>>(),
        [Some(63_000), Some(49_350)]
    );
    assert!(view.iter().all(|day| day.kept));
}

#[test]
fn holding_legs_never_pyramid_or_resolve_their_contract_again_on_a_new_day() {
    let doc = document(
        json!({ "type": "positional", "entry_dte": 4, "exit_dte": 1, "exit_at": "09:16:00" }),
        |doc| {
            let mut put = doc["legs"][0].clone();
            put["id"] = json!("put");
            put["instrument"]["side"] = json!("PE");
            doc["legs"].as_array_mut().unwrap().push(put);
        },
    );
    let out = simulate("steady", &doc, FIRST, LAST);
    assert_eq!(out.fills.len(), 4);
    assert!(
        out.fills
            .iter()
            .filter(|fill| fill.opens)
            .all(|fill| fill.date == FIRST)
    );
    assert_eq!(gross(&out), [Some(64_350), Some(50_700), Some(0)]);
    for trade in &out.trades {
        assert_eq!(trade.quantity, 65);
        assert_eq!(trade.expiry, Some(LAST));
    }
}

#[test]
fn a_prefetched_future_price_cannot_change_the_previous_sessions_fills_marks_or_events() {
    let doc = positional(4, 1, "09:16:00");
    let steady = simulate("steady", &doc, FIRST, NEXT);
    let shock = simulate("future_shock", &doc, FIRST, NEXT);
    assert!(
        steady
            .fills
            .iter()
            .filter(|fill| fill.date == FIRST)
            .all(|fill| fill.opens)
    );
    assert_eq!(steady.days[0], shock.days[0]);
    assert_eq!(
        steady
            .equity
            .iter()
            .filter(|point| point.date == FIRST)
            .collect::<Vec<_>>(),
        shock
            .equity
            .iter()
            .filter(|point| point.date == FIRST)
            .collect::<Vec<_>>()
    );
    assert_eq!(
        steady
            .events
            .iter()
            .filter(|event| event.date == FIRST)
            .collect::<Vec<_>>(),
        shock
            .events
            .iter()
            .filter(|event| event.date == FIRST)
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_failed_first_entry_filter_stands_aside_without_trying_a_later_vix() {
    let doc = document(
        json!({ "type": "positional", "entry_dte": 4, "exit_dte": 1, "exit_at": "09:16:00" }),
        |doc| {
            doc["timing"]["entry"] = json!({ "between": ["09:20:00", "09:30:00"] });
            doc["filters"]["vix"] = json!({ "op": "above", "value_x100": 1600, "at": "entry" });
        },
    );
    let out = simulate("steady", &doc, FIRST, LAST);
    assert!(out.fills.is_empty());
    assert_eq!(out.days[0].status, DayStatus::Filtered);
    assert_eq!(out.days[0].net_pnl, Some(0));
    assert_eq!(
        out.events
            .iter()
            .filter(|event| event.kind == "skip_filter")
            .count(),
        1
    );
}

#[test]
fn start_day_filters_remove_flat_entry_days_inside_the_holding_run() {
    for (key, value) in [
        ("dte", json!([0])),
        ("weekdays", json!(["mon"])),
        ("excluded_dates", json!(["2026-10-23"])),
    ] {
        let doc = document(
            json!({ "type": "positional", "entry_dte": 4, "exit_dte": 1, "exit_at": "09:16:00" }),
            |doc| doc["filters"][key] = value,
        );
        let out = simulate("steady", &doc, FIRST, LAST);
        assert!(out.fills.is_empty(), "{key}");
        assert_eq!(out.days[0].status, DayStatus::Filtered, "{key}");
        assert_eq!(out.days[0].gross_pnl, Some(0));
    }
    let doc = document(
        json!({ "type": "btst", "exit_next_day_at": "09:16:00" }),
        |doc| {
            doc["filters"]["vix"] = json!({ "op": "above", "value_x100": 1500, "at": "day_open" });
            doc["timing"]["entry"] = json!({ "at": "09:20:00" });
            doc["legs"][0]["risk"]["stop_loss"] = Value::Null;
        },
    );
    let out = simulate("steady", &doc, FIRST, NEXT);
    assert_eq!(out.days[0].status, DayStatus::Filtered);
    assert!(out.fills.iter().all(|fill| fill.date != FIRST));
}
