use super::books::{CALL_EXPR, PUT_EXPR, exits, on, premium_stop, shorts, time_exit, with};
use super::condition_sides::{PUT_DAY, run, side};
use crate::results::fills::FillReason::{Entry, OverallSl, ReEntry, Signal, Target};
use crate::results::fills::Side::{Buy, Sell};
use serde_json::{Value, json};
use time::macros::time;

#[test]
fn a_side_s_max_entries_caps_that_side_alone() {
    let twice = "(time >= 09:50:00 and time < 10:00:00) or (time >= 10:20:00 and time < 10:30:00)";
    let put = with(side(twice, &["pe_short"]), "max_entries", json!(1));
    let put = with(
        put,
        "exit_conditions",
        exits("time >= 10:05:00 and time < 10:20:00"),
    );
    let document = shorts(put, side("time >= 10:30:00", &["ce_short"]), |_| {});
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
                (time!(10:05:01), time!(10:05)),
                0,
                Buy,
                12_300,
                Signal
            ),
            on(
                PUT_DAY,
                (time!(10:30:01), time!(10:30)),
                1,
                Sell,
                8_795,
                Entry
            ),
            time_exit(PUT_DAY, 1, 7_515),
        ]
    );
}

#[test]
fn a_side_s_exit_closes_only_its_own_legs_and_the_strategy_s_exit_closes_every_side() {
    let put = with(side(PUT_EXPR, &["pe_short"]), "max_entries", json!(1));
    let put = with(put, "exit_conditions", exits("time >= 10:00:00"));
    let pair = |edit: fn(&mut Value)| shorts(put.clone(), side(CALL_EXPR, &["ce_short"]), edit);
    let opened = [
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
            (time!(10:05), time!(10:00)),
            0,
            Buy,
            12_310,
            Signal,
        ),
        on(
            PUT_DAY,
            (time!(10:20:01), time!(10:20)),
            1,
            Sell,
            9_495,
            Entry,
        ),
    ];
    let mut kept = opened.to_vec();
    kept.push(time_exit(PUT_DAY, 1, 7_515));
    assert_eq!(run(&pair(|_| {}), PUT_DAY, PUT_DAY), kept);
    let every = pair(|doc| doc["exit_conditions"] = exits("time >= 10:30:00"));
    let mut closed = opened.to_vec();
    closed.push(on(
        PUT_DAY,
        (time!(10:30:01), time!(10:30)),
        1,
        Buy,
        8_815,
        Signal,
    ));
    assert_eq!(run(&every, PUT_DAY, PUT_DAY), closed);
}

#[test]
fn a_side_whose_own_legs_are_still_closing_does_not_enter_and_spends_no_entry() {
    let rises = "(time >= 09:50:00 and time < 09:50:01) or time >= 10:00:00";
    let put = with(
        side(rises, &["pe_short"]),
        "exit_conditions",
        exits("time >= 10:00:00 and time < 10:05:00"),
    );
    let document = shorts(put, side("time >= 10:20:00", &["ce_short"]), |_| {});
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
                (time!(10:05), time!(10:00)),
                0,
                Buy,
                12_310,
                Signal
            ),
            on(
                PUT_DAY,
                (time!(10:20:01), time!(10:20)),
                1,
                Sell,
                9_495,
                Entry
            ),
            time_exit(PUT_DAY, 1, 7_515),
        ]
    );
}

#[test]
fn a_book_s_overall_re_entry_holds_every_other_side_and_starts_its_cycle_again() {
    let call = side("time >= 10:05:00", &["ce_short"]);
    let document = shorts(side(PUT_EXPR, &["pe_short"]), call, |doc| {
        doc["overall_risk"] = premium_stop(10);
        doc["overall_risk"]["target"] = json!({ "type": "premium_pct", "value": 20 });
        doc["overall_reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 });
    });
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
                (time!(10:05:01), time!(10:05)),
                0,
                Buy,
                12_300,
                OverallSl
            ),
            on(
                PUT_DAY,
                (time!(10:20), time!(10:05:01)),
                0,
                Sell,
                10_990,
                ReEntry
            ),
            on(
                PUT_DAY,
                (time!(10:30:01), time!(10:30)),
                0,
                Buy,
                8_305,
                Target
            ),
        ]
    );
}
