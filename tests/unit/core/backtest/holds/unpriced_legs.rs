use super::support::{document, gross, ms};
use super::unpriced_support::*;
use crate::backtest::days::Simulated;
use crate::results::daily::DayStatus;
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::{date, time};
use time::{Date, Time};

const RISEN: i64 = 12_000;

pub(super) fn two_books(kind: Value) -> Document {
    document(kind, |doc| {
        let mut put = doc["legs"][0].clone();
        put["id"] = json!("pe_short");
        put["instrument"]["side"] = json!("PE");
        put["strike"]["strike_paise"] = json!(PUT);
        doc["legs"] = json!([doc["legs"][0], put]);
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "15:00:00"] });
        doc["overall_risk"] = overall_stop(100_000);
        doc["entry"] = json!({
            "type": "condition_sides", "max_entries": 2, "books": "per_side",
            "sides": [
                {
                    "expr": "spot > 25010", "open": ["ce_short"],
                    "exit_conditions": [{ "expr": "time >= 10:00:00", "exit": "all" }]
                },
                { "expr": "time >= 10:00:00", "open": ["pe_short"] }
            ]
        });
    })
}

fn one_leg_gone(day: Date, clock: Time) -> Priced {
    let call = match (day == DAYS[0], clock >= time!(10:00)) {
        (true, true) => None,
        (false, true) if day == DAYS[1] => Some(RISEN),
        _ => Some(LTP),
    };
    Priced {
        spot: match clock >= time!(09:30) {
            true => SPOT + 2_000,
            false => SPOT,
        },
        call,
        ..QUIET
    }
}

fn lost(out: &Simulated) -> Vec<Date> {
    let days = out.days.iter().filter(|day| day.is_lost());
    days.map(|day| day.date).collect()
}

#[test]
fn a_cycle_that_begins_the_day_the_spoiled_one_ends_reads_as_if_it_were_alone() {
    let document = two_books(json!({ "type": "btst", "exit_next_day_at": "09:16:00" }));
    let bench = bench_of(&DAYS[..4], one_leg_gone);
    let whole = ran(&bench, &document, DAYS[0], DAYS[3]);
    let alone = ran(&bench, &document, DAYS[1], DAYS[3]);
    assert_eq!(lost(&whole), DAYS[..1]);
    let stops = said(&whole, "overall_stop");
    assert_eq!(stops.len(), 1);
    assert_eq!(stops[0].0, DAYS[1]);
    assert_eq!(stops, said(&alone, "overall_stop"));
    assert_eq!(seen_on(&whole, DAYS[1]).len(), 4);
    assert_eq!(seen_on(&whole, DAYS[1])[1..], seen_on(&alone, DAYS[1])[..]);
    assert_eq!(whole.days[1..], alone.days[..]);
    let from = ms(DAYS[1], time!(09:30:01));
    let drawn = |out: &Simulated| -> Vec<(i64, i64)> {
        let points = out.equity.iter().filter(|point| point.ts >= from);
        points.map(|point| (point.ts, point.equity)).collect()
    };
    assert_eq!(drawn(&whole), drawn(&alone));
}

#[test]
fn days_a_spoiled_cycle_still_holds_another_leg_are_lost_and_the_day_after_is_known() {
    let document = two_books(
        json!({ "type": "positional", "entry_dte": 6, "exit_dte": 1, "exit_at": "09:16:00" }),
    );
    let bench = bench_of(&DAYS, one_leg_gone);
    let out = ran(&bench, &document, DAYS[0], DAYS[4]);
    assert_eq!(lost(&out), DAYS[..4]);
    assert_eq!(out.days[4].status, DayStatus::NoTrade);
    assert_eq!(
        (out.days[4].gross_pnl, out.days[4].net_pnl),
        (Some(0), Some(0))
    );
    let put = out.trades.iter().find(|trade| trade.leg == 1).unwrap();
    assert_eq!(put.entry_ts, ms(DAYS[0], time!(10:00:01)));
    assert_eq!(put.exit_ts, Some(ms(DAYS[3], time!(09:16:01))));
    assert_eq!(put.gross_pnl, Some(-20 * LOT));
    assert_eq!(unpriced(&out).len(), 1);
}

#[test]
fn the_overall_rules_say_once_that_a_cycle_of_unknown_pnl_cannot_be_judged() {
    let document = two_books(
        json!({ "type": "positional", "entry_dte": 6, "exit_dte": 1, "exit_at": "09:16:00" }),
    );
    let bench = bench_of(&DAYS, one_leg_gone);
    let out = ran(&bench, &document, DAYS[0], DAYS[4]);
    let check_on = json!({ "type": "ltp" });
    assert_eq!(
        said(&out, "overall_risk_suspended"),
        [
            (
                DAYS[0],
                json!({ "legs": ["ce_short"], "check_on": check_on })
            ),
            (
                DAYS[1],
                json!({ "legs": [], "check_on": check_on, "reason": "cycle_pnl_unknown" })
            ),
        ]
    );
    assert_eq!(said(&out, "overall_risk_resumed"), []);
}

#[test]
fn a_flat_day_of_a_spoiled_cycle_held_nothing_and_is_known() {
    let document = document(
        json!({ "type": "positional", "entry_dte": 6, "exit_dte": 1, "exit_at": "09:16:00" }),
        |doc| {
            doc["exit_conditions"] = json!([{ "expr": "time >= 10:00:00", "exit": "all" }]);
        },
    );
    let bench = bench_of(&DAYS, one_leg_gone);
    let out = ran(&bench, &document, DAYS[0], DAYS[4]);
    assert_eq!(lost(&out), DAYS[..1]);
    assert_eq!(gross(&out)[1..], [Some(0); 4]);
    assert!(
        out.days[1..]
            .iter()
            .all(|day| day.status == DayStatus::NoTrade)
    );
}

#[test]
fn a_cycle_that_begins_after_a_flat_spoiled_one_draws_on_from_the_kept_total() {
    let document = overnight("09:20:00", "09:16:00", |doc| {
        doc["exit_conditions"] = json!([{ "expr": "time >= 10:00:00", "exit": "all" }]);
    });
    let bench = bench_of(&DAYS[..4], |day, clock| Priced {
        call: (day != DAYS[1] || clock < time!(10:00)).then_some(LTP),
        ..QUIET
    });
    let whole = ran(&bench, &document, DAYS[0], DAYS[3]);
    let alone = ran(&bench, &document, DAYS[2], DAYS[3]);
    assert_eq!(lost(&whole), [DAYS[1]]);
    assert_eq!(gross(&whole)[2..], gross(&alone)[..]);
    let known = gross(&whole)[0].unwrap();
    assert_eq!(known, -20 * LOT);
    let drawn = |out: &Simulated, less: i64| -> Vec<(i64, i64)> {
        let from = ms(DAYS[2], time!(09:20:01));
        let points = out.equity.iter().filter(|point| point.ts >= from);
        points.map(|p| (p.ts, p.equity - less)).collect()
    };
    assert!(drawn(&alone, 0).len() > 10);
    assert_eq!(drawn(&whole, known), drawn(&alone, 0));
}

fn past_the_expiry(day: Date, clock: Time) -> Priced {
    Priced {
        call: Some(match day == AFTER[2] && clock >= time!(09:30) {
            true => RISEN,
            false => LTP,
        }),
        ..QUIET
    }
}

const AFTER: [Date; 3] = [
    date!(2026 - 11 - 02),
    date!(2026 - 11 - 04),
    date!(2026 - 11 - 05),
];

#[test]
fn an_expiry_with_no_session_is_left_out_and_the_day_it_is_found_keeps_its_new_cycle() {
    let bench = bench_of(&AFTER, past_the_expiry);
    let document = overnight("09:20:00", "09:16:00", |_| {});
    let whole = ran(&bench, &document, AFTER[0], AFTER[2]);
    let alone = ran(&bench, &document, AFTER[1], AFTER[2]);
    assert_eq!(said(&whole, "expiry_session_missing").len(), 1);
    assert_eq!(lost(&whole), AFTER[..1]);
    let rows = whole.days.len() - alone.days.len();
    assert_eq!(whole.days[rows..], alone.days[..]);
    assert!(alone.days.iter().all(|day| day.net_pnl.is_some()));
    assert_eq!(whole.equity, alone.equity);
    assert_eq!(said(&whole, "overall_stop").len(), 1);
    agreed_total(&whole, &document);
}

#[test]
fn an_expiry_no_spot_could_settle_is_left_out_too() {
    let days = [AFTER[0], DAYS[4], AFTER[1], AFTER[2]];
    let bench = bench_of(&days, |day, clock| match day == DAYS[4] {
        true => Priced {
            spot: 0,
            call: None,
            ..QUIET
        },
        false => past_the_expiry(day, clock),
    });
    let document = overnight("09:20:00", "09:16:00", |_| {});
    let whole = ran(&bench, &document, days[0], days[3]);
    let alone = ran(&bench, &document, days[2], days[3]);
    let settled = said(&whole, "settlement");
    assert_eq!(settled.len(), 1);
    assert_eq!(settled[0].1["unknown"], "no_settlement_spot");
    assert_eq!(lost(&whole), days[..2]);
    assert_eq!(whole.days[2..], alone.days[..]);
    let missed = said(&whole, "entry_missed");
    assert_eq!((missed.len(), missed[0].0), (1, DAYS[4]));
    agreed_total(&whole, &document);
}
