use super::book_replay::{Replayed, at, paise};
use super::books::{
    CALL_EXPR, PUT_EXPR, exits, on, premium_stop, shorts, the_put_then_its_stop, time_exit, with,
};
use super::condition_sides::{PUT_DAY, run, side};
use crate::backtest::level_book::LevelMark;
use crate::backtest::support::{Bench, fields};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::FillReason::Entry;
use crate::results::fills::Side::Sell;
use crate::results::table::read_table;
use crate::sim::fill::Model;
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::time;

const RE_ASAP: &str = r#"{ "on": "stop_loss", "type": "re_asap", "max_count": 1 }"#;

fn events_of(document: &Document) -> Vec<(u64, String)> {
    let (folder, result) = Bench::sides().run(document, fields(PUT_DAY, PUT_DAY));
    result.unwrap();
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let kept = events.iter().filter(|event| event.kind != "order");
    kept.map(|event| ((event.ts / 1000) as u64, event.kind.clone()))
        .collect()
}

fn limited(edit: impl FnOnce(&mut Value)) -> Document {
    shorts(
        side(PUT_EXPR, &["pe_short"]),
        side(CALL_EXPR, &["ce_short"]),
        |doc| {
            let mut risk = premium_stop(10);
            risk["daily_limits"] = json!({ "max_loss_paise": 80_000, "max_profit_paise": null });
            doc["overall_risk"] = risk;
            edit(doc);
        },
    )
}

#[test]
fn a_daily_limit_reached_in_the_second_a_book_stop_fires_ends_the_day() {
    let document = limited(|_| {});
    assert_eq!(run(&document, PUT_DAY, PUT_DAY), the_put_then_its_stop());
    let stopped = at(time!(10:05));
    let events = events_of(&document);
    assert!(
        events.contains(&(stopped, "overall_stop".into())),
        "{events:?}"
    );
    assert!(
        events.contains(&(stopped, "daily_limit".into())),
        "{events:?}"
    );
}

#[test]
fn an_overall_re_entry_armed_that_second_never_reopens_a_day_the_limit_closed() {
    let document = limited(|doc| doc["overall_reentry"] = serde_json::from_str(RE_ASAP).unwrap());
    assert_eq!(run(&document, PUT_DAY, PUT_DAY), the_put_then_its_stop());
}

#[test]
fn an_overall_re_entry_reopens_its_side_so_its_later_edge_is_a_leg_open() {
    let twice = "(time >= 09:50:00 and time < 10:00:00) or time >= 10:30:00";
    let document = shorts(
        side(twice, &["pe_short"]),
        side("time >= 16:00:00", &["ce_short"]),
        |doc| {
            doc["overall_risk"] = premium_stop(10);
            doc["overall_reentry"] = serde_json::from_str(RE_ASAP).unwrap();
        },
    );
    let replayed = Replayed::of(&document);
    assert_eq!(
        replayed.levels.marks,
        [
            (
                at(time!(09:50)),
                LevelMark::Entry {
                    side: 0,
                    legs: vec![0]
                }
            ),
            (
                at(time!(10:30)),
                LevelMark::Spent {
                    side: 0,
                    why: "leg_open"
                }
            ),
        ]
    );
}

#[test]
fn a_side_that_resolves_no_leg_counts_its_entry_and_starts_no_book() {
    let put = with(
        side("time >= 09:20:00", &["pe_short"]),
        "exit_conditions",
        exits("time >= 09:45:00"),
    );
    let document = shorts(put, side("time >= 09:45:00", &["ce_short"]), |doc| {
        doc["overall_risk"] = premium_stop(10);
        doc["on_unresolved_leg"] = json!("skip_leg");
        doc["entry"]["max_entries"] = json!(3);
        doc["legs"][1]["strike"] = json!({ "type": "premium_lte", "threshold_paise": 100 });
    });
    let replayed = Replayed::of(&document);
    let handed = at(time!(09:45));
    assert_eq!(
        replayed.levels.marks,
        [
            (
                at(time!(09:20)),
                LevelMark::Entry {
                    side: 0,
                    legs: vec![0]
                }
            ),
            (
                handed,
                LevelMark::Spent {
                    side: 1,
                    why: "not_entered"
                }
            ),
            (handed, LevelMark::Exit { index: 0 }),
        ]
    );
    let events = events_of(&document);
    assert!(
        events.contains(&(at(time!(09:50)), "overall_stop".into())),
        "{events:?}"
    );
}

#[test]
fn the_replay_draws_a_new_book_s_base_at_the_second_its_first_fill_lands() {
    let document = shorts(
        side(PUT_EXPR, &["pe_short"]),
        side(CALL_EXPR, &["ce_short"]),
        |doc| {
            let mut risk = premium_stop(10);
            risk["check_on"] = json!({ "type": "candle_close", "timeframe": "1m" });
            doc["overall_risk"] = risk;
        },
    );
    let replayed = Replayed::of(&document);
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
    assert_eq!(replayed.fills(), wanted);
    assert_eq!(run(&document, PUT_DAY, PUT_DAY), wanted);
    assert_eq!(
        replayed.steps("book:base"),
        [
            (at(time!(09:50:01)), paise(0)),
            (at(time!(10:05)), None),
            (at(time!(10:20:01)), paise(-(12_300 - 10_780) * 65)),
            (at(time!(15:15:01)), None),
        ]
    );
}

#[test]
fn a_close_that_cannot_fill_before_the_close_hands_over_to_no_side() {
    let put = with(
        side("time >= 09:20:00", &["pe_short"]),
        "exit_conditions",
        exits("time >= 15:15:01"),
    );
    let document = shorts(put, side("time >= 15:15:01", &["ce_short"]), |doc| {
        doc["timing"]["entry"]["between"] = json!(["09:20:00", "15:30:00"]);
        doc["timing"]["exit_time"] = json!("15:39:59");
    });
    let replayed = Replayed::with(
        &document,
        Model::Touch {
            delay_seconds: 1_499,
        },
    );
    let late = at(time!(15:15:01));
    assert_eq!(
        replayed.levels.marks,
        [
            (
                at(time!(09:20)),
                LevelMark::Entry {
                    side: 0,
                    legs: vec![0]
                }
            ),
            (
                late,
                LevelMark::Spent {
                    side: 1,
                    why: "leg_open"
                }
            ),
            (late, LevelMark::Exit { index: 0 }),
        ]
    );
    let entered = replayed
        .outcome
        .events
        .iter()
        .filter(|event| event.leg == Some(1));
    assert_eq!(entered.count(), 0);
}
