use super::support::{gross, ms};
use super::unmarked::*;
use super::unpriced_support::*;
use crate::backtest::days::Simulated;
use crate::results::daily::DailyRow;
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::time;
use time::{Date, Time};

const LATER: i64 = 10_400;

fn money(out: &Simulated, of: impl Fn(&DailyRow) -> Option<i64>) -> Vec<Option<i64>> {
    out.days.iter().map(of).collect()
}

fn closed(out: &Simulated) -> Vec<i32> {
    out.days.iter().map(|day| day.trades).collect()
}

fn counted_on(date: Date) -> String {
    format!(
        "no price that day for a position held over it, its fills, charges and gain or loss are counted on {date}"
    )
}

fn agrees_with_its_trades(out: &Simulated, document: &Document) {
    agreed_total(out, document);
    let kept = out.days.iter().filter(|day| !day.status.is_gap());
    let kept: Vec<&DailyRow> = kept.collect();
    let days: i32 = kept.iter().map(|day| day.trades).sum();
    assert_eq!(days as usize, kept_trades(out, document).len());
    let slippage: Option<i64> = kept.iter().map(|day| day.spread_slippage).sum();
    let fills: Option<i64> = out.fills.iter().map(|fill| fill.spread_slippage).sum();
    assert_eq!(slippage, fills);
    for day in kept {
        let net = day
            .gross_pnl
            .zip(day.charges)
            .map(|(gross, spent)| gross - spent);
        assert_eq!((day.net_pnl, net.is_some()), (net, true), "{}", day.date);
    }
}

#[test]
fn an_entry_day_with_no_price_counts_its_fills_and_charges_on_the_next_marked_day() {
    let document = held(1, |_| {});
    let priced = ran(
        &bench_of(&DAYS[..4], levels(&[])),
        &document,
        DAYS[0],
        DAYS[3],
    );
    let bench = bench_of(&DAYS[..4], |date, clock| Priced {
        call: levels(&[])(date, clock).call,
        ..untraded_on(DAYS[0])(date, clock)
    });
    let out = ran(&bench, &document, DAYS[0], DAYS[3]);
    let last = change(RISEN, HIGHER + 10);
    let expected = [None, Some(ENTERED), change(LTP, RISEN), last];
    assert_eq!(gross(&out), expected);
    assert_eq!(statuses(&out), [LOST, TRADED, TRADED, TRADED]);
    assert_eq!(why(&out, DAYS[0]), counted_on(DAYS[1]));
    let charged = money(&priced, |day| day.charges);
    assert!(charged[0] > Some(0));
    let moved = [None, charged[0], charged[2], charged[3]];
    assert_eq!(money(&out, |day| day.charges), moved);
    assert!(out.equity.iter().all(|point| point.date != DAYS[0]));
    assert!(out.path.iter().all(|stretch| stretch.date != DAYS[0]));
    assert_eq!(
        agreed_total(&out, &document),
        agreed_total(&priced, &document)
    );
}

#[test]
fn every_day_up_to_the_next_mark_is_counted_on_it_the_one_that_traded_with_its_charges() {
    let document = held(1, |_| {});
    let last = change(RISEN, HIGHER + 10);
    let whole = change(LTP - 10, RISEN);
    let unpriced = bench_of(&DAYS[..4], untraded_on(DAYS[0]));
    let out = ran(&unpriced, &document, DAYS[0], DAYS[3]);
    assert_eq!(gross(&out), [None, None, whole, last]);
    assert_eq!(statuses(&out), [LOST, LOST, TRADED, TRADED]);
    assert_eq!(why(&out, DAYS[0]), counted_on(DAYS[2]));
    assert!(why(&out, DAYS[1]).ends_with("its gain or loss is counted on 2026-10-30"));
    agreed_total(&out, &document);
    let missing = without_the_second_session(untraded_on(DAYS[0]));
    let out = ran(&missing, &document, DAYS[0], DAYS[3]);
    assert_eq!(gross(&out), [None, None, whole, last]);
    assert_eq!(statuses(&out), [LOST, LOST, TRADED, TRADED]);
    assert!(why(&out, DAYS[1]).ends_with("its gain or loss is counted on 2026-10-30"));
    let dates: Vec<Date> = out.left_out.iter().map(|out| out.date).collect();
    assert_eq!(dates, DAYS[..2]);
    agreed_total(&out, &document);
}

fn beside_a_put(edit: impl Fn(&mut Value)) -> Document {
    held(1, |doc| {
        let mut put = doc["legs"][0].clone();
        put["id"] = json!("pe_short");
        put["instrument"]["side"] = json!("PE");
        put["strike"]["strike_paise"] = json!(PUT);
        edit(&mut put);
        doc["legs"].as_array_mut().unwrap().push(put);
    })
}

#[test]
fn a_day_another_leg_left_counts_its_trade_and_its_charges_on_the_next_marked_day() {
    let bench = bench_of(&DAYS[..4], |date, clock| Priced {
        spot: match date == DAYS[1] && clock >= time!(10:00) {
            true => SPOT + 10_000,
            false => SPOT,
        },
        put: Some(match date == DAYS[1] {
            true => LATER,
            false => LTP,
        }),
        ..levels(&DAYS_GONE[..1])(date, clock)
    });
    let targeted = beside_a_put(|put| {
        put["risk"]["target"] = json!({ "type": "underlying", "value_paise": 5_000 });
    });
    let out = ran(&bench, &targeted, DAYS[0], DAYS[3]);
    let left = out.fills.iter().find(|fill| !fill.opens).unwrap();
    assert_eq!(left.ts, ms(DAYS[1], time!(10:00:01)));
    let of_the_put = change(LTP, LATER + 10).unwrap();
    let of_the_call = change(LTP, RISEN).unwrap();
    let expected = [
        Some(2 * ENTERED),
        None,
        Some(of_the_put + of_the_call),
        change(RISEN, HIGHER + 10),
    ];
    assert_eq!(gross(&out), expected);
    assert_eq!(statuses(&out), [TRADED, LOST, TRADED, TRADED]);
    assert_eq!(closed(&out), [0, 0, 1, 1]);
    assert_eq!(why(&out, DAYS[1]), counted_on(DAYS[2]));
    agrees_with_its_trades(&out, &targeted);
}

#[test]
fn a_re_entry_of_the_same_holding_counts_on_the_next_marked_day_too() {
    let bench = bench_of(&DAYS[..4], |date, clock| {
        let after = date == DAYS[1] && clock >= time!(09:30);
        Priced {
            call: Some(match (date == DAYS[1], after) {
                (true, true) => 13_000,
                _ => LTP,
            }),
            volume: match date == DAYS[1] && clock > time!(09:30) {
                true => 0,
                false => QUIET.volume,
            },
            ..QUIET
        }
    });
    let again = held(1, |doc| {
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 25 });
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 });
    });
    let out = ran(&bench, &again, DAYS[0], DAYS[3]);
    let on_the_day = out.fills.iter().filter(|fill| fill.date == DAYS[1]);
    assert_eq!(on_the_day.count(), 2);
    let stopped = change(LTP, 13_010).unwrap() + change(12_990, LTP).unwrap();
    assert_eq!(gross(&out)[1..3], [None, Some(stopped)]);
    assert_eq!(statuses(&out), [TRADED, LOST, TRADED, TRADED]);
    assert_eq!(closed(&out), [0, 0, 1, 1]);
    assert_eq!(why(&out, DAYS[1]), counted_on(DAYS[2]));
    agreed_total(&out, &again);
}

fn as_they_were(out: &Simulated, unknown: &[usize]) {
    for place in unknown {
        assert_eq!(gross(out)[*place], None, "{place}");
        assert_eq!(statuses(out)[*place], TRADED, "{place}");
        assert!(out.days[*place].charges.is_some(), "{place}");
    }
    assert_eq!(out.left_out, []);
}

#[test]
fn a_day_two_positions_traded_on_keeps_its_unknown_and_so_does_the_next() {
    let bench = bench_of(&DAYS[..4], |date, clock| Priced {
        call: levels(&[])(date, clock).call,
        ..untraded_on(DAYS[1])(date, clock)
    });
    let out = ran(&bench, &overnight_again(&DAYS[2..]), DAYS[0], DAYS[3]);
    assert_eq!(out.trades.len(), 2);
    assert_eq!(gross(&out)[0], Some(ENTERED));
    as_they_were(&out, &[1, 2]);
}

#[test]
fn the_same_day_is_known_once_the_later_of_its_two_positions_is_left_out() {
    let document = overnight_again(&DAYS[2..]);
    let bench = bench_of(&DAYS[..4], |date, clock| Priced {
        call: levels(&DAYS[2..])(date, clock).call,
        ..untraded_on(DAYS[0])(date, clock)
    });
    let out = ran(&bench, &document, DAYS[0], DAYS[3]);
    assert_eq!(left_out(&out, &document).len(), 1);
    let first = change(LTP - 10, LTP + 10);
    assert_eq!(gross(&out), [None, first, None, Some(0)]);
    assert_eq!(statuses(&out)[..3], [LOST, TRADED, LOST]);
    assert_eq!(why(&out, DAYS[0]), counted_on(DAYS[1]));
    let entry = out.fills[0].charges.total().unwrap();
    let exit = out.fills[1].charges.total().unwrap();
    let paise = i64::try_from((entry + exit + 999_999_999) / 1_000_000_000).unwrap();
    assert_eq!(out.days[1].charges, Some(paise));
    agreed_total(&out, &document);
}

#[test]
fn a_position_the_range_ends_with_or_left_out_whole_reads_as_it_did() {
    let open = held(0, |_| {});
    let bench = bench_of(&DAYS[..4], untraded_on(DAYS[0]));
    let out = ran(&bench, &open, DAYS[0], DAYS[3]);
    assert_eq!(said(&out, "holding_unclosed").len(), 1);
    as_they_were(&out, &[0, 1, 2]);
    let document = held(1, |_| {});
    let never = bench_of(&DAYS[..4], |date: Date, clock: Time| Priced {
        call: (date != DAYS[3]).then_some(LTP),
        ..untraded_on(DAYS[0])(date, clock)
    });
    let out = ran(&never, &document, DAYS[0], DAYS[3]);
    assert_eq!(statuses(&out), [LOST; 4]);
    assert_eq!(left_out(&out, &document).len(), 1);
    assert_eq!(out.left_out, []);
}
