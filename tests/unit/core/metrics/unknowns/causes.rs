use super::support::{
    EARLY, HELD, Late, OTHER, PLAN, PLAN_STARTS, closed, day_of, event, filled, gap, late_plan_run,
    plan_rows, unexited, unpriced,
};
use super::*;
use crate::adjust::counted::OWN_DAYS;
use crate::costs::brokerage::Plan;
use crate::results::fills::ChargeComponents;
use crate::results::support::charges;
use crate::tables::InstrumentKind;
use time::macros::date;

fn sources(late: &Late) -> Sources<'_> {
    Sources {
        days: &late.days,
        trades: &late.trades,
        fills: &late.fills,
        events: &[],
        counted_on: &OWN_DAYS,
    }
}

fn seen(rows: &[crate::tables::BrokeragePlanRow]) -> PlanSeen<'_> {
    PlanSeen {
        plan: Plan {
            name: PLAN,
            rows,
            freezes: crate::costs::freeze::Freezes::NONE,
        },
        run_kind: InstrumentKind::IndexOption,
    }
}

fn part<'a>(found: &'a [Cause], name: &str) -> &'a Cause {
    found
        .iter()
        .find(|cause| cause.part == name)
        .unwrap_or_else(|| panic!("no {name} among {found:?}"))
}

#[test]
fn a_plan_that_starts_mid_range_leaves_brokerage_unknown_on_the_fills_before_it_and_says_so() {
    let late = late_plan_run();
    let rows = plan_rows();
    let found = causes(&sources(&late), Some(seen(&rows)));
    let brokerage = part(&found, "brokerage");
    assert_eq!(
        (
            brokerage.fills,
            brokerage.trades,
            brokerage.days,
            brokerage.first_day,
            brokerage.last_day
        ),
        (Some(4), 2, 2, EARLY[0], EARLY[1])
    );
    assert_eq!(
        brokerage.no_plan_row,
        vec![PlanGap {
            plan: PLAN.to_string(),
            instrument_kind: "index_option",
            from: Some(PLAN_STARTS),
        }]
    );
    assert_eq!(brokerage.follows, None);
    let gst = part(&found, "gst");
    assert_eq!((gst.fills, gst.days), (Some(4), 2));
    assert_eq!(gst.follows, Some("brokerage"));
    assert!(gst.no_plan_row.is_empty());
    assert_eq!(found.len(), 2, "{found:?}");
}

#[test]
fn a_plan_with_no_row_for_the_kind_traded_names_no_first_day() {
    let late = late_plan_run();
    let mut rows = plan_rows();
    rows[0].instrument_kind = InstrumentKind::IndexFuture;
    let found = causes(&sources(&late), Some(seen(&rows)));
    let brokerage = part(&found, "brokerage");
    assert_eq!(brokerage.fills, Some(4));
    assert_eq!(
        brokerage.no_plan_row,
        vec![PlanGap {
            plan: PLAN.to_string(),
            instrument_kind: "index_option",
            from: None,
        }]
    );
}

#[test]
fn without_the_plans_rows_the_part_and_its_counts_are_still_named() {
    let late = late_plan_run();
    let found = causes(&sources(&late), None);
    let brokerage = part(&found, "brokerage");
    assert_eq!((brokerage.fills, brokerage.days), (Some(4), 2));
    assert!(brokerage.no_plan_row.is_empty());
}

#[test]
fn gst_unknown_on_its_own_row_follows_nothing() {
    let no_gst = ChargeComponents {
        gst: None,
        ..charges()
    };
    let late = Late {
        days: vec![day_of(EARLY[0], Some(1_000), None)],
        trades: vec![closed(1, EARLY[0], None)],
        fills: vec![
            filled(1, EARLY[0], true, no_gst),
            filled(2, EARLY[0], false, unpriced()),
        ],
    };
    let found = causes(&sources(&late), None);
    assert_eq!(part(&found, "gst").follows, None);
    assert_eq!(part(&found, "gst").fills, Some(2));
    assert_eq!(part(&found, "brokerage").fills, Some(1));
}

#[test]
fn a_day_the_view_removes_or_a_gap_names_nothing() {
    let mut late = late_plan_run();
    late.days[0].kept = false;
    let found = causes(&sources(&late), None);
    let brokerage = part(&found, "brokerage");
    assert_eq!(
        (brokerage.fills, brokerage.days, brokerage.first_day),
        (Some(2), 1, EARLY[1])
    );
    late.days[1] = gap(EARLY[1]);
    assert!(causes(&sources(&late), None).is_empty());
}

#[test]
fn a_trade_with_no_exit_names_its_exit_price_and_the_engines_reason() {
    let day = EARLY[0];
    let late = Late {
        days: vec![day_of(day, None, Some(0))],
        trades: vec![unexited(1, day, HELD)],
        fills: vec![filled(1, day, true, charges())],
    };
    let events = [
        event(
            day,
            "holding_unclosed",
            Some(HELD),
            r#"{"unknown":"run_ended_without_exit","expiry":null}"#,
        ),
        event(day, "unfilled_at_close", Some(OTHER), r#"{"valued":false}"#),
    ];
    let found = causes(
        &Sources {
            events: &events,
            ..sources(&late)
        },
        None,
    );
    let exit = part(&found, EXIT_PRICE);
    assert_eq!(
        (exit.fills, exit.trades, exit.days, exit.first_day),
        (None, 1, 1, day)
    );
    assert_eq!(exit.engine, vec!["run_ended_without_exit".to_string()]);
    let gross = part(&found, GROSS_PNL);
    assert_eq!((gross.trades, gross.days, gross.last_day), (1, 1, day));
}

#[test]
fn an_open_trade_s_engine_cause_reads_events_of_its_own_key() {
    let day = EARLY[0];
    let late = Late {
        days: vec![day_of(day, None, Some(0))],
        trades: vec![unexited(1, day, HELD)],
        fills: vec![filled(1, day, true, charges())],
    };
    let unclosed = |on: &str, reason: &str| {
        let detail = format!(r#"{{"unknown":"{reason}","expiry":null}}"#);
        event(day, "holding_unclosed", Some(on), &detail)
    };
    let events = [
        unclosed(OTHER, "expiry_session_missing"),
        unclosed(HELD, "run_ended_without_exit"),
    ];
    let found = causes(
        &Sources {
            events: &events,
            ..sources(&late)
        },
        None,
    );
    let exit = part(&found, EXIT_PRICE);
    assert_eq!(exit.engine, vec!["run_ended_without_exit".to_string()]);
}

#[test]
fn a_day_with_no_price_for_a_held_position_names_the_mark_and_the_gap_before_it() {
    let held = date!(2026 - 11 - 03);
    let late = Late {
        days: vec![
            day_of(EARLY[0], Some(500), Some(0)),
            gap(EARLY[1]),
            day_of(held, None, Some(0)),
        ],
        trades: vec![],
        fills: vec![],
    };
    let events = [
        event(
            EARLY[1],
            "holding_gap",
            None,
            r#"{"positions_held":true,"unknown":"missing_session"}"#,
        ),
        event(
            held,
            "holding_mark",
            Some(HELD),
            r#"{"ltp_paise":null,"unknown":"no_session_price"}"#,
        ),
        event(
            held,
            "holding_mark",
            Some(OTHER),
            r#"{"ltp_paise":900,"unknown":null}"#,
        ),
    ];
    let found = causes(
        &Sources {
            events: &events,
            ..sources(&late)
        },
        None,
    );
    let gross = part(&found, GROSS_PNL);
    assert_eq!((gross.days, gross.first_day, gross.trades), (1, held, 0));
    assert_eq!(
        gross.engine,
        vec![
            "missing_session".to_string(),
            "no_session_price".to_string()
        ]
    );
}

#[test]
fn a_fill_with_no_seen_price_names_its_measured_slippage() {
    let mut late = late_plan_run();
    late.fills[0].spread_slippage = None;
    let found = causes(&sources(&late), None);
    let slippage = part(&found, MEASURED_SLIPPAGE);
    assert_eq!(
        (
            slippage.fills,
            slippage.trades,
            slippage.days,
            slippage.first_day
        ),
        (Some(1), 1, 1, EARLY[0])
    );
}

#[test]
fn a_cause_is_written_with_its_days_as_dates_and_leaves_out_what_it_lacks() {
    let late = late_plan_run();
    let rows = plan_rows();
    let found = causes(&sources(&late), Some(seen(&rows)));
    let written = serde_json::to_value(part(&found, "brokerage")).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "part": "brokerage", "fills": 4, "trades": 2, "days": 2,
            "first_day": "2026-10-29", "last_day": "2026-10-30",
            "no_plan_row": [
                { "plan": PLAN, "instrument_kind": "index_option", "from": "2026-11-02" }
            ],
        })
    );
    let gst = serde_json::to_value(part(&found, "gst")).unwrap();
    assert_eq!(gst["follows"], "brokerage");
    assert!(gst.get("no_plan_row").is_none() && gst.get("engine").is_none());
}
