use super::support::*;
use crate::archive::support::{Cell, cell_frame, write_day_file};
use crate::backtest::days::Simulated;
use crate::backtest::input::RunFields;
use crate::backtest::support::{Bench, fields};
use crate::clock::unix_second;
use crate::results::daily::DayStatus;
use crate::results::fills::FillReason;
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::{date, time};
use time::{Date, Time};

const ATM: i64 = 2_500_000;
const EXPIRY: &str = "2026-10-27";
const CLOCKS: [Time; 10] = [
    time!(09:15),
    time!(09:15:30),
    time!(09:16),
    time!(09:16:01),
    time!(09:20),
    time!(09:20:01),
    time!(09:30),
    time!(09:30:01),
    time!(15:15),
    time!(15:15:01),
];

struct Quoted {
    spot: i64,
    call: i64,
    oi: i64,
}

fn quoted(call: i64) -> Quoted {
    Quoted {
        spot: ATM,
        call,
        oi: 4_000,
    }
}

fn cell(ltp: i64, oi: i64) -> Cell {
    Cell {
        ltp,
        oi,
        volume: 900,
        bid: ltp - 10,
        ask: ltp + 10,
    }
}

fn archive(days: &[(Date, &str)], frame: impl Fn(Date, Time) -> Option<Quoted>) -> Bench {
    let root = tempfile::tempdir().unwrap();
    for (day, expiry) in days {
        let frames: Vec<Vec<u8>> = CLOCKS
            .iter()
            .filter_map(|clock| Some((clock, frame(*day, *clock)?)))
            .map(|(clock, Quoted { spot, call, oi })| {
                let other = cell(9_000, 4_000);
                let rows = [
                    (ATM - 5_000, other, other),
                    (ATM, cell(call, oi), other),
                    (ATM + 5_000, other, other),
                ];
                cell_frame(unix_second(*day, *clock) * 1_000, spot, &rows)
            })
            .collect();
        let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
        write_day_file(root.path(), "NIFTY", &day.to_string(), expiry, &records);
    }
    Bench::written(root)
}

fn btst_until(exit: &str, change: impl FnOnce(&mut Value)) -> Document {
    document(json!({ "type": "btst", "exit_next_day_at": exit }), change)
}

fn entered(out: &Simulated) -> Vec<i64> {
    let opens = out.fills.iter().filter(|fill| fill.opens);
    opens.map(|fill| fill.decision_ts).collect()
}

fn days_that_said(out: &Simulated, kind: &str) -> Vec<Date> {
    let said = out.events.iter().filter(|event| event.kind == kind);
    said.map(|event| event.date).collect()
}

#[test]
fn a_btst_strategy_still_holding_at_its_entry_time_misses_that_day_and_enters_the_next() {
    let document = btst_until("09:16:00", |doc| {
        doc["timing"]["entry"] = json!({ "at": "09:15:00" });
    });
    let out = simulate("steady", &document, FIRST, LAST);
    assert_eq!(
        entered(&out),
        [ms(FIRST, time!(09:15)), ms(LAST, time!(09:15))]
    );
    assert_eq!(days_that_said(&out, "entry_missed"), [NEXT]);
}

#[test]
fn days_with_no_frame_at_the_entry_time_do_not_close_the_days_after_them() {
    let document = btst_until("09:16:00", |doc| {
        doc["timing"]["entry"] = json!({ "at": "15:15:00" });
    });
    let out = simulate("steady", &document, FIRST, LAST);
    assert_eq!(entered(&out), [ms(LAST, time!(15:15))]);
    assert_eq!(days_that_said(&out, "entry_missed"), [FIRST, NEXT]);
}

#[test]
fn a_day_an_in_run_filter_removed_leaves_the_next_day_free_to_enter() {
    let vix = |at: &str| json!({ "op": "above", "value_x100": 1500, "at": at });
    for (key, value) in [
        ("weekdays", json!(["mon"])),
        ("excluded_dates", json!([FIRST.to_string()])),
        ("dte", json!([1])),
        ("vix", vix("day_open")),
    ] {
        for entry in [
            json!({ "at": "09:20:00" }),
            json!({ "between": ["09:20:00", "09:30:00"] }),
        ] {
            let document = btst_until("09:16:00", |doc| {
                doc["filters"][key] = value.clone();
                doc["timing"]["entry"] = entry.clone();
            });
            let out = simulate("steady", &document, FIRST, NEXT);
            assert_eq!(out.days[0].status, DayStatus::Filtered, "{key} {entry}");
            assert_eq!(entered(&out), [ms(NEXT, time!(09:20))], "{key} {entry}");
        }
    }
    let document = btst_until("09:16:00", |doc| {
        doc["filters"]["vix"] = vix("entry");
        doc["timing"]["entry"] = json!({ "at": "10:00:00" });
    });
    let out = simulate("held_filter", &document, NEXT, LAST);
    assert_eq!(out.days[0].status, DayStatus::Filtered);
    assert_eq!(entered(&out), [ms(LAST, time!(10:00))]);
}

#[test]
fn a_day_whose_leg_did_not_resolve_leaves_the_next_day_free_to_enter() {
    for unresolved in ["skip_day", "skip_leg"] {
        let document = btst_until("09:16:00", |doc| {
            doc["on_unresolved_leg"] = json!(unresolved);
        });
        let out = simulate("no_axis", &document, NEXT, LAST);
        assert_eq!(days_that_said(&out, "unresolved_leg"), [NEXT]);
        assert_eq!(entered(&out), [ms(LAST, time!(09:20))], "{unresolved}");
    }
}

#[test]
fn an_entry_order_that_never_filled_leaves_the_next_day_free_to_enter() {
    let days = [(FIRST, EXPIRY), (NEXT, EXPIRY)];
    for (cancel, said) in [
        (Value::Null, "entry_unfilled"),
        (json!(10), "entry_cancelled"),
    ] {
        let bench = archive(&days, |day, _| {
            Some(Quoted {
                oi: if day == FIRST { 0 } else { 4_000 },
                ..quoted(10_000)
            })
        });
        let document = btst_until("09:30:00", |doc| {
            doc["unfilled_entry_cancel_seconds"] = cancel;
        });
        let out = bench.simulate(&document, fields(FIRST, NEXT), None);
        assert_eq!(days_that_said(&out, said), [FIRST]);
        assert_eq!(entered(&out), [ms(NEXT, time!(09:20))], "{said}");
    }
}

#[test]
fn a_momentum_wait_that_saw_no_move_notes_its_price_again_the_next_day() {
    let document = btst_until("09:16:00", |doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:16:00", "09:30:00"] });
        doc["legs"][0]["momentum"] = json!({ "type": "points_up", "value": 90 });
    });
    let out = simulate("steady", &document, FIRST, NEXT);
    assert_eq!(entered(&out), [ms(NEXT, time!(09:16:01))]);
}

#[test]
fn a_breakout_whose_order_a_filter_refused_may_fire_again_the_next_day() {
    let days = [(FIRST, EXPIRY), (NEXT, EXPIRY)];
    let bench = archive(&days, |_, clock| {
        Some(Quoted {
            spot: if clock < time!(09:20) { ATM } else { ATM + 900 },
            ..quoted(10_000)
        })
    });
    let document = btst_until("09:16:00", |doc| {
        doc["filters"]["weekdays"] = json!(["mon"]);
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "09:30:00"] });
        let opened = json!({ "open": [doc["legs"][0]["id"]] });
        doc["entry"] = json!({
            "type": "range_breakout", "kind": "intraday", "source": "spot",
            "range_start": "09:15:00", "range_end": "09:16:00", "breakout": "high",
            "buffer": { "type": "points", "value_paise": 500 },
            "on_high": opened, "on_low": { "open": [] },
            "stop_loss_at_range": null, "check_on": { "type": "ltp" }
        });
    });
    let out = bench.simulate(&document, fields(FIRST, NEXT), None);
    assert_eq!(days_that_said(&out, "breakout"), [FIRST, NEXT]);
    assert_eq!(entered(&out), [ms(NEXT, time!(09:20))]);
}

#[test]
fn a_positional_strategy_that_missed_one_cycle_enters_the_next() {
    let second: Date = date!(2026 - 10 - 30);
    let after: Date = date!(2026 - 11 - 02);
    let days = [
        (FIRST, EXPIRY),
        (NEXT, EXPIRY),
        (second, "2026-11-03"),
        (after, "2026-11-03"),
    ];
    let bench = archive(&days, |day, clock| {
        (day != FIRST || clock >= time!(09:30)).then(|| quoted(10_000))
    });
    let document = positional(4, 1, "09:16:00");
    let out = bench.simulate(&document, fields(FIRST, after), None);
    assert_eq!(days_that_said(&out, "entry_missed"), [FIRST]);
    assert_eq!(
        fills(&out),
        [
            (
                ms(second, time!(09:20:01)),
                ms(second, time!(09:20)),
                9_990,
                FillReason::Entry
            ),
            (
                ms(after, time!(09:16:01)),
                ms(after, time!(09:16)),
                10_010,
                FillReason::TimeExit
            ),
        ]
    );
}

#[test]
fn a_cycle_that_opened_and_was_stopped_out_still_waits_for_its_exit_day() {
    let document = btst_until("09:25:00", |doc| {
        doc["legs"][0]["action"] = json!("buy");
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 10 });
    });
    let out = simulate("steady", &document, FIRST, LAST);
    assert_eq!(out.fills[1].reason, FillReason::StopLoss);
    assert_eq!(out.fills[1].date, FIRST);
    assert_eq!(
        entered(&out),
        [ms(FIRST, time!(09:20)), ms(LAST, time!(09:20))]
    );
}

#[test]
fn an_indicator_over_earlier_days_is_known_on_the_day_that_follows_a_filtered_one() {
    let start: Date = date!(2026 - 10 - 21);
    let days = [
        (start, EXPIRY),
        (date!(2026 - 10 - 22), EXPIRY),
        (FIRST, EXPIRY),
        (NEXT, EXPIRY),
    ];
    let bench = archive(&days, |day, clock| {
        Some(Quoted {
            spot: ATM + if day == FIRST { 1_000 } else { 0 },
            ..quoted(if clock < time!(09:30) { 10_000 } else { 11_100 })
        })
    });
    let document = btst_until("09:16:00", |doc| {
        doc["filters"]["weekdays"] = json!(["mon"]);
        doc["legs"][0]["risk"]["stop_loss"] = json!({
            "type": "expr_at_entry", "as": "points",
            "expr": "bar(spot, \"1d\").close - bar(spot, \"1d\").close[2]"
        });
    });
    let whole = bench.simulate(&document, fields(start, NEXT), None);
    let alone = bench.simulate(&document, fields(NEXT, NEXT), None);
    assert_eq!(
        fills(&whole)
            .iter()
            .map(|(_, decided, _, reason)| (*decided, *reason))
            .collect::<Vec<_>>(),
        [
            (ms(NEXT, time!(09:20)), FillReason::Entry),
            (ms(NEXT, time!(09:30)), FillReason::StopLoss),
        ]
    );
    assert_eq!(fills(&whole), fills(&alone));
}

#[test]
fn an_index_option_held_overnight_keeps_its_stop_on_the_underlying_from_its_entry_s_spot() {
    let days = [(FIRST, EXPIRY), (NEXT, EXPIRY)];
    let bench = archive(&days, |day, _| {
        let spot = if day == FIRST { ATM } else { ATM + 2_000 };
        Some(Quoted {
            spot,
            ..quoted(10_000)
        })
    });
    let stop = json!({ "type": "underlying", "value_paise": 1_000 });
    let held = btst_until("09:30:00", |doc| {
        doc["legs"][0]["risk"]["stop_loss"] = stop.clone();
    });
    let out = bench.simulate(&held, fields(FIRST, NEXT), None);
    let fill = &out.fills[1];
    assert_eq!((fill.date, fill.reason), (NEXT, FillReason::StopLoss));
    assert_eq!(fill.decision_ts, ms(NEXT, time!(09:15)));
}

#[test]
fn an_index_option_filled_in_its_day_s_last_step_keeps_its_levels_on_the_underlying_overnight() {
    let days = [(FIRST, EXPIRY), (NEXT, EXPIRY)];
    let bench = archive(&days, |day, _| {
        let spot = if day == FIRST { ATM } else { ATM + 2_000 };
        Some(Quoted {
            spot,
            ..quoted(10_000)
        })
    });
    let of = |paise: i64| json!({ "type": "underlying", "value_paise": paise });
    for (action, level, reason) in [
        ("sell", "stop_loss", FillReason::StopLoss),
        ("buy", "target", FillReason::Target),
    ] {
        let held = btst_until("09:30:00", |doc| {
            doc["timing"]["entry"]["at"] = json!("15:15:01");
            doc["filters"]["weekdays"] = json!(["fri"]);
            doc["legs"][0]["action"] = json!(action);
            doc["legs"][0]["risk"][level] = of(1_000);
        });
        let asked = RunFields {
            fill_delay_seconds: Some(0),
            ..fields(FIRST, NEXT)
        };
        let out = bench.simulate(&held, asked, None);
        let told: Vec<(Date, FillReason)> = out
            .fills
            .iter()
            .map(|fill| (fill.date, fill.reason))
            .collect();
        assert_eq!(
            told,
            [(FIRST, FillReason::Entry), (NEXT, reason)],
            "{action}"
        );
        assert_eq!(out.fills[1].decision_ts, ms(NEXT, time!(09:15)));
    }
}
