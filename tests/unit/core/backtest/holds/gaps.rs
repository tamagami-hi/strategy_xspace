use super::support::*;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::backtest::support::Bench;
use crate::instrument::of_day::option_key;
use crate::results::daily::DayStatus;
use crate::sim::quote::{Instrument, Quotes};
use crate::spec::series::column_of;
use crate::spec::series::columns;
use crate::view::View;
use std::sync::Arc;
use time::macros::time;

#[test]
fn absent_held_prices_or_axis_cells_never_fill_from_an_old_sessions_price() {
    for case in ["no_price", "no_axis"] {
        let out = simulate(case, &btst(), FIRST, NEXT);
        assert_eq!(out.fills.len(), 1, "{case}");
        assert_eq!(gross(&out), [None, None]);
        assert!(out.days.iter().all(|day| day.is_lost()));
        assert_eq!(
            (out.trades[0].exit_price, out.trades[0].gross_pnl),
            (None, None)
        );
        assert!(out.events.iter().any(
            |event| event.kind == "unfilled_at_close" && event.detail == r#"{"valued":false}"#
        ));
    }
}

#[test]
fn a_rolled_chain_never_quotes_an_old_expiry_or_another_security_at_the_same_strike() {
    let doc = btst();
    let bench = Bench::holds("rolled");
    let wanted: Vec<_> = columns(&doc).into_iter().map(column_of).collect();
    let underlying = Underlying::from_name("NIFTY").unwrap();
    let first = Arc::new(DayColumns::open(&bench.archive, underlying, FIRST, &wanted).unwrap());
    let mut old_view = View::new(first);
    old_view.advance(ms(FIRST, time!(09:20)) as u64 / 1000);
    let snapshot = old_view.latest().unwrap();
    let call = crate::archive::chain::columns::Side::Call;
    let held_key = option_key("NIFTY", LAST, 2_500_000, call).unwrap();
    assert_eq!(snapshot.key(call, 1), Ok(held_key));
    let held = Instrument::new(held_key, false).unwrap();
    let next = Arc::new(DayColumns::open(&bench.archive, underlying, NEXT, &wanted).unwrap());
    let mut view = View::new(next);
    let now = ms(NEXT, time!(09:16)) as u64 / 1000;
    view.advance(now);
    assert_eq!(Quotes::at(&view, &held, now), None);
    assert_eq!(Quotes::latest(&view, &held), None);
    let expiry = view.latest().unwrap().expiry_date();
    let other = option_key("BANKNIFTY", expiry, 2_500_000, call).unwrap();
    let wrong = Instrument::new(other, false).unwrap();
    assert_eq!(Quotes::at(&view, &wrong, now), None);
}

#[test]
fn a_rolled_chain_leaves_the_old_contracts_exit_unknown_instead_of_switching_expiries() {
    let out = simulate("rolled", &btst(), FIRST, NEXT);
    assert_eq!(out.fills.len(), 1);
    assert_eq!(gross(&out), [None, None]);
    assert_eq!(out.trades[0].expiry, Some(LAST));
    assert_eq!(out.trades[0].exit_price, None);
}

#[test]
fn a_missing_session_keeps_the_position_and_the_next_day_counts_from_the_last_mark() {
    let out = simulate("missing", &btst(), FIRST, LAST);
    assert_eq!(out.fills.iter().filter(|fill| fill.opens).count(), 1);
    assert_eq!(out.days[1].status, DayStatus::NoData);
    let from_the_last_mark = (9_000 - 7_020) * 65;
    assert_eq!(gross(&out), [Some(65_000), None, Some(from_the_last_mark)]);
    assert!(out.fills.iter().all(|fill| fill.date != NEXT));
    assert_eq!(out.trades[0].entry_date, FIRST);
    assert!(
        out.events
            .iter()
            .any(|event| event.kind == "holding_gap" && event.date == NEXT)
    );
}

#[test]
fn a_missing_session_while_flat_keeps_the_next_day_s_pnl_known() {
    let out = simulate("missing", &positional(4, 2, "09:25:00"), FIRST, LAST);
    assert_eq!(out.fills.len(), 2);
    assert!(out.fills.iter().all(|fill| fill.date == FIRST));
    assert_eq!(out.days[1].status, DayStatus::NoData);
    assert_eq!(gross(&out), [Some(96_200), None, Some(0)]);
    assert_eq!(out.days[2].net_pnl, Some(0));
    assert!(out.events.iter().any(|event| event.kind == "holding_gap"
        && event.date == NEXT
        && event.detail.contains(r#""positions_held":false"#)));
}

#[test]
fn an_incomplete_holding_range_has_no_forced_close_or_fabricated_final_pnl() {
    let out = simulate("steady", &btst(), FIRST, FIRST);
    assert_eq!(out.fills.len(), 1);
    assert_eq!(out.trades.len(), 1);
    assert_eq!(out.trades[0].exit_fill_id, None);
    assert_eq!(out.trades[0].exit_ts, None);
    assert_eq!(gross(&out), [None]);
    assert!(
        out.events
            .iter()
            .any(|event| event.kind == "holding_unclosed")
    );
}

#[test]
fn a_missing_expiry_session_has_unknown_costs_and_never_settles_from_a_later_chains_spot() {
    let doc = document(
        serde_json::json!({ "type": "positional", "entry_dte": 1, "exit_dte": 0, "exit_at": "15:50:00" }),
        |doc| doc["session"]["end"] = serde_json::json!("16:00:00"),
    );
    let out = simulate(
        "missing_expiry",
        &doc,
        NEXT,
        time::macros::date!(2026 - 10 - 28),
    );
    assert!(out.unknown_charges.contains("no_expiry_session"));
    assert_eq!(out.fills.len(), 1);
    assert_eq!(out.trades.len(), 1);
    assert_eq!(
        out.trades[0].exit_reason,
        crate::results::fills::FillReason::Expiry
    );
    assert_eq!(out.trades[0].exit_price, None);
    assert_eq!(out.days[1].status, DayStatus::NoData);
    assert!(out.days[0].is_lost());
    assert_eq!(out.days[2].net_pnl, Some(0));
    assert!(
        out.events
            .iter()
            .any(|event| event.kind == "expiry_session_missing")
    );
}
