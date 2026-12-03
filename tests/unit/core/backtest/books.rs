use super::condition_sides::{CALL_DAY, PUT_DAY, book, leg, row, run, side};
use super::leg_risk::Row;
use crate::results::fills::FillReason::{Entry, OverallSl, Signal, StopLoss, TimeExit};
use crate::results::fills::Side::{Buy, Sell};
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::time;
use time::{Date, Time};

pub(super) const PUT_EXPR: &str = "spot < 24970";
pub(super) const CALL_EXPR: &str = "spot > 25050";

pub(super) fn exits(expr: &str) -> Value {
    json!([{ "expr": expr, "exit": "all" }])
}

pub(super) fn premium_stop(pct: i64) -> Value {
    json!({
        "stop_loss": { "type": "premium_pct", "value": pct }, "target": null,
        "trailing": null, "lock_and_trail": null, "check_on": { "type": "ltp" }
    })
}

pub(super) fn per_side(
    legs: Vec<Value>,
    sides: Vec<Value>,
    edit: impl FnOnce(&mut Value),
) -> Document {
    book(legs, sides, |doc| {
        doc["entry"]["books"] = json!("per_side");
        doc["timing"] = json!({
            "entry": { "between": ["09:20:00", "15:00:00"] },
            "exit_time": "15:10:00",
            "no_reentry_after": null
        });
        doc["exit_conditions"] = json!([]);
        edit(doc);
    })
}

pub(super) fn shorts(put: Value, call: Value, edit: impl FnOnce(&mut Value)) -> Document {
    let legs = vec![
        leg("pe_short", "PE", "sell", "ATM"),
        leg("ce_short", "CE", "sell", "ATM"),
    ];
    per_side(legs, vec![put, call], edit)
}

pub(super) fn with(mut side: Value, key: &str, value: Value) -> Value {
    side[key] = value;
    side
}

pub(super) fn on(
    day: Date,
    (filled, decided): (Time, Time),
    leg: u16,
    side: crate::results::fills::Side,
    price: i64,
    reason: crate::results::fills::FillReason,
) -> Row {
    row(day, (filled, decided), leg, side, price, reason)
}

pub(super) fn time_exit(day: Date, leg: u16, price: i64) -> Row {
    on(
        day,
        (time!(15:15:01), time!(15:15)),
        leg,
        Buy,
        price,
        TimeExit,
    )
}

pub(super) fn the_put_then_its_stop() -> [Row; 2] {
    [
        on(
            PUT_DAY,
            (time!(09:50:01), time!(09:50)),
            0,
            Sell,
            10_780,
            Entry,
        ),
        on(
            PUT_DAY,
            (time!(10:05:01), time!(10:05)),
            0,
            Buy,
            12_300,
            OverallSl,
        ),
    ]
}

pub(super) fn spike_pair() -> Document {
    let legs = vec![
        leg("pe_short", "PE", "sell", "ATM"),
        leg("pe_hedge", "PE", "buy", "OTM4"),
        leg("ce_short", "CE", "sell", "ATM"),
        leg("ce_hedge", "CE", "buy", "OTM4"),
    ];
    let put = side(PUT_EXPR, &["pe_short", "pe_hedge"]);
    let put = with(put, "max_entries", json!(1));
    let put = with(put, "exit_conditions", exits("time >= 10:00:00"));
    let call = with(
        side("time >= 10:00:00", &["ce_short", "ce_hedge"]),
        "max_entries",
        json!(1),
    );
    per_side(legs, vec![put, call], |doc| {
        doc["overall_risk"] = premium_stop(50);
    })
}

#[test]
fn the_spike_pair_s_call_enters_in_the_second_the_put_s_own_exit_is_queued() {
    let document = spike_pair();
    let hand_over = (time!(10:05), time!(10:00));
    assert_eq!(
        run(&document, PUT_DAY, PUT_DAY),
        [
            on(
                PUT_DAY,
                (time!(09:50:01), time!(09:50)),
                0,
                Sell,
                10_780,
                Entry
            ),
            on(
                PUT_DAY,
                (time!(09:50:01), time!(09:50)),
                1,
                Buy,
                4_800,
                Entry
            ),
            on(PUT_DAY, hand_over, 0, Buy, 12_310, Signal),
            on(PUT_DAY, hand_over, 1, Sell, 6_290, Signal),
            on(PUT_DAY, hand_over, 2, Sell, 11_090, Entry),
            on(PUT_DAY, hand_over, 3, Buy, 5_110, Entry),
            time_exit(PUT_DAY, 2, 10_515),
            on(
                PUT_DAY,
                (time!(15:15:01), time!(15:15)),
                3,
                Sell,
                4_495,
                TimeExit
            ),
        ]
    );
}

#[test]
fn after_the_overall_stop_ends_the_put_s_book_the_call_enters_on_its_rise() {
    let document = shorts(
        side(PUT_EXPR, &["pe_short"]),
        side(CALL_EXPR, &["ce_short"]),
        |doc| doc["overall_risk"] = premium_stop(10),
    );
    let mut wanted = the_put_then_its_stop().to_vec();
    wanted.push(on(
        PUT_DAY,
        (time!(10:20:01), time!(10:20)),
        1,
        Sell,
        9_495,
        Entry,
    ));
    wanted.push(time_exit(PUT_DAY, 1, 7_515));
    assert_eq!(run(&document, PUT_DAY, PUT_DAY), wanted);
}

#[test]
fn one_shared_book_named_or_not_still_ends_the_day_at_the_overall_stop() {
    let shared = |named: bool| {
        shorts(
            side(PUT_EXPR, &["pe_short"]),
            side(CALL_EXPR, &["ce_short"]),
            |doc| {
                doc["overall_risk"] = premium_stop(10);
                let entry = doc["entry"].as_object_mut().unwrap();
                match named {
                    true => entry.insert("books".into(), json!("shared")),
                    false => entry.remove("books"),
                };
            },
        )
    };
    let named = run(&shared(true), PUT_DAY, PUT_DAY);
    assert_eq!(named, the_put_then_its_stop());
    assert_eq!(run(&shared(false), PUT_DAY, PUT_DAY), named);
}

#[test]
fn a_daily_limit_or_a_complete_square_off_still_ends_the_day_for_every_side() {
    let limited = shorts(
        side(PUT_EXPR, &["pe_short"]),
        side(CALL_EXPR, &["ce_short"]),
        |doc| {
            let mut risk = premium_stop(10);
            risk["stop_loss"] = Value::Null;
            risk["daily_limits"] = json!({ "max_loss_paise": 60_000, "max_profit_paise": null });
            doc["overall_risk"] = risk;
        },
    );
    assert_eq!(run(&limited, PUT_DAY, PUT_DAY), the_put_then_its_stop());
    let complete = shorts(
        side(PUT_EXPR, &["pe_short"]),
        side(CALL_EXPR, &["ce_short"]),
        |doc| {
            doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 10 });
            doc["leg_settings"]["square_off"] = json!("complete");
        },
    );
    let [entry, _] = the_put_then_its_stop();
    let stopped = on(
        PUT_DAY,
        (time!(10:05:01), time!(10:05)),
        0,
        Buy,
        12_300,
        StopLoss,
    );
    assert_eq!(run(&complete, PUT_DAY, PUT_DAY), [entry, stopped]);
}

#[test]
fn the_call_s_premium_pct_stop_reads_only_its_own_first_fills() {
    let put = with(
        side("time >= 09:20:00", &["pe_short"]),
        "exit_conditions",
        exits("time >= 09:35:00"),
    );
    let document = shorts(put, side("time >= 09:40:00", &["ce_short"]), |doc| {
        doc["overall_risk"] = premium_stop(15);
    });
    assert_eq!(
        run(&document, CALL_DAY, CALL_DAY),
        [
            on(
                CALL_DAY,
                (time!(09:25), time!(09:20)),
                0,
                Sell,
                9_990,
                Entry
            ),
            on(
                CALL_DAY,
                (time!(09:40), time!(09:35)),
                0,
                Buy,
                9_910,
                Signal
            ),
            on(
                CALL_DAY,
                (time!(09:45), time!(09:40)),
                1,
                Sell,
                10_190,
                Entry
            ),
            on(
                CALL_DAY,
                (time!(09:50:01), time!(09:50)),
                1,
                Buy,
                12_200,
                OverallSl
            ),
        ]
    );
}

#[test]
fn at_a_hand_over_the_call_s_cycle_never_reads_the_put_s_exit_filled_after_it() {
    let put = with(
        side("time >= 09:20:00", &["pe_short"]),
        "exit_conditions",
        exits("time >= 09:45:00"),
    );
    let document = shorts(put, side("time >= 09:45:00", &["ce_short"]), |doc| {
        doc["overall_risk"] = premium_stop(10);
    });
    let hand_over = (time!(09:50), time!(09:45));
    assert_eq!(
        run(&document, PUT_DAY, PUT_DAY),
        [
            on(PUT_DAY, (time!(09:25), time!(09:20)), 0, Sell, 9_890, Entry),
            on(PUT_DAY, hand_over, 0, Buy, 12_310, Signal),
            on(PUT_DAY, hand_over, 1, Sell, 9_690, Entry),
            on(
                PUT_DAY,
                (time!(10:20:01), time!(10:20)),
                1,
                Buy,
                11_015,
                OverallSl
            ),
        ]
    );
}

#[test]
fn a_side_whose_book_the_overall_stop_ended_does_not_enter_again_that_day() {
    let again = "(time >= 09:50:00 and time < 10:05:01) or time >= 10:20:00";
    let document = shorts(
        side(again, &["pe_short"]),
        side("time >= 10:30:00", &["ce_short"]),
        |doc| {
            doc["overall_risk"] = premium_stop(10);
            doc["entry"]["max_entries"] = json!(3);
        },
    );
    let mut wanted = the_put_then_its_stop().to_vec();
    wanted.push(on(
        PUT_DAY,
        (time!(10:30:01), time!(10:30)),
        1,
        Sell,
        8_795,
        Entry,
    ));
    wanted.push(time_exit(PUT_DAY, 1, 7_515));
    assert_eq!(run(&document, PUT_DAY, PUT_DAY), wanted);
}
