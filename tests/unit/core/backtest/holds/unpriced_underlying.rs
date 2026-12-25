use super::support::{document, gross, ms};
use super::unpriced_support::*;
use crate::backtest::days::Simulated;
use crate::backtest::support::fields;
use crate::results::daily::{DAILY_FILE, DayStatus};
use crate::results::fills::FillReason;
use crate::results::table::read_table;
use crate::results::view::ViewDay;
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::time;
use time::{Date, Time};

const RISEN: i64 = SPOT + 10_000;
const LATER: i64 = 12_000;

fn stop_on_the_underlying(doc: &mut Value) {
    doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "underlying", "value_paise": 5_000 });
}

fn intraday(exit: &str, change: impl FnOnce(&mut Value)) -> Document {
    document(json!({ "type": "intraday" }), |doc| {
        doc["timing"]["entry"] = json!({ "at": "09:20:00" });
        doc["timing"]["exit_time"] = json!(exit);
        stop_on_the_underlying(doc);
        change(doc);
    })
}

fn gone_until(day: Date, back: Time) -> impl Fn(Date, Time) -> Priced {
    move |date, clock| {
        let gone = date == day && clock >= time!(09:30) && clock < back;
        let after = date == day && clock >= back;
        Priced {
            spot: match date == day && clock == time!(09:30) {
                true => RISEN,
                false => SPOT,
            },
            call: match (gone, after) {
                (true, _) => None,
                (_, true) => Some(LATER),
                _ => Some(LTP),
            },
            ..QUIET
        }
    }
}

type Seen = (i64, i64, u16, i64, FillReason);

fn exits(out: &Simulated) -> Vec<Seen> {
    let closing = out.fills.iter().filter(|fill| !fill.opens);
    let seen = closing.map(|fill| {
        (
            fill.decision_ts,
            fill.ts,
            fill.leg,
            fill.fill_price,
            fill.reason,
        )
    });
    seen.collect()
}

fn waited() -> Vec<(Date, Value)> {
    let detail = json!({ "reason": "stop_loss", "spot_paise": RISEN });
    vec![(DAYS[0], detail)]
}

fn at(clock: Time) -> i64 {
    ms(DAYS[0], clock)
}

#[test]
fn the_exit_waits_through_the_time_exit_for_the_leg_s_next_price() {
    let bench = bench_of(&DAYS[..1], gone_until(DAYS[0], time!(15:00)));
    let out = ran(&bench, &intraday("10:00:00", |_| {}), DAYS[0], DAYS[0]);
    let stopped = (
        at(time!(09:30)),
        at(time!(15:00)),
        0,
        LATER + 10,
        FillReason::StopLoss,
    );
    assert_eq!(exits(&out), [stopped]);
    assert_eq!(said(&out, "exit_awaits_price"), waited());
    assert_eq!(gross(&out), [Some((LTP - 10 - LATER - 10) * LOT)]);
}

#[test]
fn a_replay_waits_for_the_leg_s_price_as_its_run_does() {
    let bench = bench_of(&DAYS[..1], gone_until(DAYS[0], time!(10:00)));
    let document = intraday("15:15:00", |_| {});
    let run = ran(&bench, &document, DAYS[0], DAYS[0]);
    let replay = replayed(&bench, &document, DAYS[0]);
    assert_eq!(said(&run, "exit_awaits_price"), waited());
    assert_eq!((replay.fills, replay.events), (run.fills, run.events));
}

#[test]
fn a_leg_never_priced_again_that_day_loses_the_day_as_any_unpriced_exit_does() {
    let bench = bench_of(&DAYS[..2], gone_until(DAYS[0], time!(15:30)));
    let document = intraday("15:15:00", |_| {});
    let out = ran(&bench, &document, DAYS[0], DAYS[1]);
    assert_eq!(said(&out, "exit_awaits_price"), waited());
    assert_eq!(
        said(&out, "unfilled_at_close"),
        [(DAYS[0], json!({ "valued": false }))]
    );
    let reason = out.trades[0].exit_reason;
    assert_eq!(
        (reason, out.trades[0].exit_price),
        (FillReason::StopLoss, None)
    );
    let (folder, summary) = bench.run(&document, fields(DAYS[0], DAYS[1]));
    let view = folder.path().join("analysis/base/view").join(DAILY_FILE);
    let view: Vec<ViewDay> = read_table(&view).unwrap();
    let statuses: Vec<DayStatus> = view.iter().map(|day| day.day.status).collect();
    assert_eq!(statuses, [DayStatus::NoData, DayStatus::Traded]);
    assert!(summary.unwrap().metrics.net_pnl.value.is_some());
}

#[test]
fn a_held_leg_never_priced_again_that_day_leaves_out_its_own_holding_alone() {
    let document = overnight("09:20:00", "09:16:00", |doc| {
        stop_on_the_underlying(doc);
        doc["filters"]["excluded_dates"] = json!([DAYS[3].to_string()]);
    });
    let bench = bench_of(&DAYS[..4], gone_until(DAYS[0], time!(15:30)));
    let out = ran(&bench, &document, DAYS[0], DAYS[3]);
    let after = ran(&bench, &document, DAYS[1], DAYS[3]);
    assert_eq!(said(&out, "exit_awaits_price"), waited());
    assert_eq!(said(&out, "cycle_left_out").len(), 1);
    assert_eq!(gross(&out)[0], None);
    assert_eq!(out.days[0].status, DayStatus::NoData);
    assert_eq!(gross(&out)[1..], gross(&after)[..]);
    agreed_total(&out, &document);
}

#[test]
fn a_complete_square_off_closes_the_priced_legs_at_once_and_this_one_when_it_is_priced() {
    let bench = bench_of(&DAYS[..1], gone_until(DAYS[0], time!(10:00)));
    let both = intraday("15:15:00", |doc| {
        let mut put = doc["legs"][0].clone();
        put["id"] = json!("pe_short");
        put["instrument"]["side"] = json!("PE");
        put["strike"]["strike_paise"] = json!(PUT);
        put["risk"]["stop_loss"] = Value::Null;
        doc["legs"].as_array_mut().unwrap().push(put);
        doc["leg_settings"]["square_off"] = json!("complete");
    });
    let out = ran(&bench, &both, DAYS[0], DAYS[0]);
    let decided = at(time!(09:30));
    let stop = FillReason::StopLoss;
    assert_eq!(
        exits(&out),
        [
            (decided, at(time!(09:30:01)), 1, LTP + 10, stop),
            (decided, at(time!(10:00)), 0, LATER + 10, stop),
        ]
    );
    assert_eq!(said(&out, "exit_awaits_price"), waited());
    assert_eq!(said(&out, "square_off").len(), 1);
}

#[test]
fn a_re_entry_waits_until_the_exit_that_waited_has_filled() {
    let bench = bench_of(&DAYS[..1], gone_until(DAYS[0], time!(10:00)));
    let again = intraday("15:15:00", |doc| {
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 });
    });
    let out = ran(&bench, &again, DAYS[0], DAYS[0]);
    let seen: Vec<(i64, FillReason)> = out.fills.iter().map(|f| (f.ts, f.reason)).collect();
    assert_eq!(
        seen,
        [
            (at(time!(09:20:01)), FillReason::Entry),
            (at(time!(10:00)), FillReason::StopLoss),
            (at(time!(10:00:01)), FillReason::ReEntry),
            (at(time!(15:15:01)), FillReason::TimeExit),
        ]
    );
    let armed = said(&out, "re_entry_armed");
    assert_eq!(armed, [(DAYS[0], json!({ "on": "stop_loss" }))]);
}

#[test]
fn the_overall_stop_waits_with_the_leg_and_judges_what_its_price_made_of_the_day() {
    let bench = bench_of(&DAYS[..1], gone_until(DAYS[0], time!(10:00)));
    let limited = intraday("15:15:00", |doc| {
        doc["overall_risk"] = overall_stop(100_000)
    });
    let out = ran(&bench, &limited, DAYS[0], DAYS[0]);
    assert_eq!(exits(&out)[0].4, FillReason::StopLoss);
    let suspended = json!({ "legs": ["ce_short"], "check_on": { "type": "ltp" } });
    assert_eq!(said(&out, "overall_risk_suspended"), [(DAYS[0], suspended)]);
    let mtm = (LTP - 10 - LATER - 10) * LOT;
    assert_eq!(
        said(&out, "overall_stop"),
        [(DAYS[0], json!({ "mtm_paise": mtm }))]
    );
}

#[test]
fn a_run_whose_level_is_reached_while_the_leg_is_priced_says_nothing_new() {
    let bench = bench_of(&DAYS[..1], |_, clock| Priced {
        spot: match clock >= time!(09:30) {
            true => RISEN,
            false => SPOT,
        },
        ..QUIET
    });
    let out = ran(&bench, &intraday("15:15:00", |_| {}), DAYS[0], DAYS[0]);
    assert_eq!(exits(&out)[0].1, at(time!(09:30:01)));
    assert_eq!(said(&out, "exit_awaits_price"), []);
}

fn on_the_close(timeframe: &str) -> Document {
    document(
        json!({ "type": "positional", "entry_dte": 6, "exit_dte": 0, "exit_at": "10:00:00" }),
        |doc| {
            doc["timing"]["entry"] = json!({ "at": "09:20:00" });
            stop_on_the_underlying(doc);
            let close = json!({ "type": "candle_close", "timeframe": timeframe });
            doc["legs"][0]["risk"]["check_on"] = close;
        },
    )
}

#[test]
fn a_day_s_bar_with_no_price_of_the_leg_is_judged_the_next_morning_as_a_priced_one_is() {
    let bench = |priced: bool| {
        bench_of(&DAYS[..4], move |date, clock| Priced {
            spot: match date > DAYS[1] || (date == DAYS[1] && clock >= time!(15:00)) {
                true => RISEN,
                false => SPOT,
            },
            call: (priced || date != DAYS[1]).then_some(LTP),
            ..QUIET
        })
    };
    let morning = (
        ms(DAYS[2], time!(09:15)),
        ms(DAYS[2], time!(09:16)),
        0,
        LTP + 10,
        FillReason::StopLoss,
    );
    for priced in [true, false] {
        let out = ran(&bench(priced), &on_the_close("1d"), DAYS[0], DAYS[3]);
        assert_eq!(exits(&out), [morning], "{priced}");
        assert_eq!(said(&out, "exit_awaits_price"), [], "{priced}");
    }
}

#[test]
fn a_bar_a_gap_ends_is_judged_after_it_and_waits_only_where_the_leg_has_no_price_then() {
    let bench = |back: Time| {
        bench_of(&DAYS[..1], move |_, clock| Priced {
            spot: match clock > time!(09:30) {
                true => RISEN,
                false => SPOT,
            },
            call: (clock < time!(09:30) || clock >= back).then_some(LTP),
            ..QUIET
        })
    };
    let on_bars = intraday("15:15:00", |doc| {
        let close = json!({ "type": "candle_close", "timeframe": "10m" });
        doc["legs"][0]["risk"]["check_on"] = close;
    });
    let filled = (
        at(time!(10:00)),
        at(time!(10:00:01)),
        0,
        LTP + 10,
        FillReason::StopLoss,
    );
    for (back, says) in [
        (time!(09:30), vec![]),
        (time!(10:00), vec![]),
        (time!(10:00:01), waited()),
    ] {
        let out = ran(&bench(back), &on_bars, DAYS[0], DAYS[0]);
        assert_eq!(exits(&out), [filled], "{back}");
        assert_eq!(said(&out, "exit_awaits_price"), says, "{back}");
    }
}

#[test]
fn a_trail_on_the_underlying_follows_it_through_a_day_the_leg_has_no_price() {
    let bench = |lowest: i64| {
        bench_of(&DAYS[..4], move |date, clock| Priced {
            spot: match date {
                _ if date == DAYS[1] && clock >= time!(10:00) => lowest,
                _ if date >= DAYS[2] => SPOT - 500,
                _ => SPOT,
            },
            call: (date != DAYS[1]).then_some(LTP),
            ..QUIET
        })
    };
    let kind = json!({
        "type": "positional", "entry_dte": 6, "exit_dte": 1, "exit_at": "15:00:00"
    });
    let trailed = document(kind, |doc| {
        doc["timing"]["entry"] = json!({ "at": "09:20:00" });
        stop_on_the_underlying(doc);
        let step = json!({ "type": "underlying", "value_paise": 1_000 });
        doc["legs"][0]["risk"]["trailing"] = json!({ "x": step, "y": step });
    });
    let on_time = (ms(DAYS[3], time!(15:00)), FillReason::TimeExit);
    let on_the_trail = (ms(DAYS[2], time!(09:15)), FillReason::Trail);
    for (lowest, ended) in [(SPOT - 500, on_time), (SPOT - 6_000, on_the_trail)] {
        let out = ran(&bench(lowest), &trailed, DAYS[0], DAYS[3]);
        let exit = exits(&out)[0];
        assert_eq!((exit.0, exit.4), ended, "{lowest}");
        assert_eq!(said(&out, "exit_awaits_price"), [], "{lowest}");
        agreed_total(&out, &trailed);
    }
}
