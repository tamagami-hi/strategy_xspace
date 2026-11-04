use super::support::*;
use crate::results::fills::FillReason;
use serde_json::{Value, json};
use time::macros::time;

fn reentry(change: impl FnOnce(&mut Value)) -> crate::spec::document::Document {
    document(
        json!({ "type": "positional", "entry_dte": 4, "exit_dte": 0, "exit_at": "15:15:00" }),
        |doc| {
            doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 25 });
            doc["legs"][0]["reentry"] =
                json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 });
            change(doc);
        },
    )
}

#[test]
fn stop_levels_first_fill_and_the_reentry_budget_survive_each_overnight_boundary() {
    let out = simulate("reentry", &reentry(|_| {}), FIRST, LAST);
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
                ms(NEXT, time!(09:15:02)),
                ms(NEXT, time!(09:15:01)),
                12_510,
                FillReason::StopLoss
            ),
            (
                ms(NEXT, time!(10:00:02)),
                ms(NEXT, time!(10:00:01)),
                9_990,
                FillReason::ReEntry
            ),
            (
                ms(LAST, time!(09:15:02)),
                ms(LAST, time!(09:15:01)),
                12_500,
                FillReason::StopLoss
            ),
        ]
    );
    assert_eq!(gross(&out), [Some(65_000), Some(-196_300), Some(-195_000)]);
    assert_eq!(
        out.trades
            .iter()
            .map(|trade| trade.re_entry_count)
            .collect::<Vec<_>>(),
        [0, 1]
    );
    assert_eq!(
        out.trades
            .iter()
            .map(|trade| trade.gross_pnl)
            .collect::<Vec<_>>(),
        [Some(-163_150); 2]
    );
    assert_eq!(
        out.fills
            .iter()
            .map(|fill| fill.fill_id)
            .collect::<Vec<_>>(),
        [1, 2, 3, 4]
    );
}

#[test]
fn overall_mtm_includes_prior_session_realisation_since_the_holding_cycle_entry() {
    let doc = reentry(|doc| {
        doc["overall_risk"] = json!({ "stop_loss": { "type": "mtm", "value_paise": -200_000 }, "check_on": { "type": "ltp" } });
    });
    let out = simulate("reentry", &doc, FIRST, LAST);
    assert_eq!(out.trades.len(), 2);
    assert_eq!(out.trades[1].exit_reason, FillReason::OverallSl);
    let event = out
        .events
        .iter()
        .find(|event| event.kind == "overall_stop")
        .unwrap();
    assert_eq!(event.ts, ms(LAST, time!(09:15)));
    assert_eq!(event.detail, r#"{"mtm_paise":-325455}"#);
}

#[test]
fn no_reentry_after_is_the_current_sessions_clock_not_the_original_entry_dates_clock() {
    let doc = reentry(|doc| doc["timing"]["no_reentry_after"] = json!("09:30:00"));
    let out = simulate("reentry", &doc, FIRST, LAST);
    assert_eq!(out.fills.len(), 2);
    assert_eq!(out.fills[1].date, NEXT);
    assert_eq!(out.fills[1].reason, FillReason::StopLoss);
    assert_eq!(gross(&out), [Some(65_000), Some(-228_150), Some(0)]);
}

#[test]
fn a_completed_btst_cycle_can_start_again_only_when_all_legs_are_flat() {
    let doc = document(
        json!({ "type": "btst", "exit_next_day_at": "09:16:00" }),
        |doc| doc["filters"]["dte"] = json!([1, 4]),
    );
    let out = simulate("steady", &doc, FIRST, LAST);
    assert_eq!(out.fills.len(), 4);
    assert_eq!(
        out.fills
            .iter()
            .filter(|fill| fill.opens)
            .map(|fill| fill.date)
            .collect::<Vec<_>>(),
        [FIRST, NEXT]
    );
    assert_eq!(gross(&out), [Some(65_000), Some(83_850), Some(24_700)]);
    assert_eq!(
        out.trades
            .iter()
            .map(|trade| trade.gross_pnl)
            .collect::<Vec<_>>(),
        [Some(116_350), Some(57_200)]
    );
}

#[test]
fn an_expiry_settlement_ends_the_btst_cycle_before_the_next_days_entry_window() {
    let doc = document(
        json!({ "type": "btst", "exit_next_day_at": "09:16:00" }),
        |doc| doc["timing"]["entry"] = json!({ "at": "09:15:00" }),
    );
    let next = time::macros::date!(2026 - 10 - 28);
    let out = simulate("expired_btst", &doc, LAST, next);
    let entries: Vec<_> = out
        .fills
        .iter()
        .filter(|fill| fill.opens)
        .map(|fill| (fill.date, fill.decision_ts))
        .collect();
    assert_eq!(
        entries,
        [
            (LAST, ms(LAST, time!(09:15))),
            (next, ms(next, time!(09:15)))
        ]
    );
    assert_eq!(out.trades[0].exit_reason, FillReason::Expiry);
    assert_eq!(out.trades[0].gross_pnl, Some(455_000));
    assert_eq!(out.trades[1].exit_price, None);
}

#[test]
fn a_day_filter_refusing_a_reentry_preserves_its_budget_and_waiting_trigger_for_the_next_day() {
    let doc = reentry(|doc| doc["filters"]["dte"] = json!([0, 4]));
    let out = simulate("reentry", &doc, FIRST, LAST);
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
                ms(NEXT, time!(09:15:02)),
                ms(NEXT, time!(09:15:01)),
                12_510,
                FillReason::StopLoss
            ),
            (
                ms(LAST, time!(10:00:01)),
                ms(LAST, time!(10:00)),
                9_990,
                FillReason::ReEntry
            ),
            (
                ms(LAST, time!(15:15:01)),
                ms(LAST, time!(15:15)),
                9_010,
                FillReason::TimeExit
            ),
        ]
    );
    assert_eq!(gross(&out), [Some(65_000), Some(-228_150), Some(63_700)]);
    assert_eq!(out.trades[1].re_entry_count, 1);
}

#[test]
fn a_filter_that_refuses_a_re_entry_on_a_held_day_leaves_the_held_leg_s_stop_working() {
    let document = reentry(|doc| {
        let mut held = doc["legs"][0].clone();
        held["id"] = json!("pe_short");
        held["instrument"]["side"] = json!("PE");
        held["reentry"] = Value::Null;
        doc["legs"] = json!([doc["legs"][0], held]);
        doc["filters"]["vix"] = json!({ "op": "above", "value_x100": 1500, "at": "entry" });
    });
    let out = simulate("held_filter", &document, FIRST, LAST);
    let next: Vec<_> = fills(&out)
        .into_iter()
        .filter(|fill| fill.1 >= ms(NEXT, time!(09:15)) && fill.1 < ms(LAST, time!(09:15)))
        .collect();
    assert_eq!(
        next,
        [
            (
                ms(NEXT, time!(09:15:02)),
                ms(NEXT, time!(09:15:01)),
                12_510,
                FillReason::StopLoss
            ),
            (
                ms(NEXT, time!(11:00:01)),
                ms(NEXT, time!(11:00)),
                12_010,
                FillReason::StopLoss
            ),
        ]
    );
}
