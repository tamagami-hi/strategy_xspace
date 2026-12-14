use crate::backtest::input::RunError;
use crate::backtest::support::{Bench, edited, example, fields, files_in};
use crate::clock::unix_second;
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::read_table;
use serde_json::{Value, json};
use time::macros::{date, time};
use time::{Date, Time};

const DAY_1: Date = date!(2026 - 10 - 26);
const DAY_2: Date = date!(2026 - 10 - 28);
const NO_ENTRY_PRICE: Date = date!(2026 - 10 - 20);

fn ms(date: Date, at: Time) -> i64 {
    unix_second(date, at) as i64 * 1000
}

fn one_leg_with_momentum(momentum: Value) -> crate::spec::document::Document {
    edited(|json| {
        json["timing"]["entry"] = json!({ "between": ["09:20:00", "09:30:00"] });
        json["timing"]["exit_time"] = Value::from("09:45:00");
        json["parameters"] = json!({});
        json["overall_risk"] = Value::Null;
        let mut leg = json["legs"][0].clone();
        leg["risk"]["stop_loss"] = Value::Null;
        leg["reentry"] = Value::Null;
        leg["momentum"] = momentum;
        json["legs"] = json!([leg]);
    })
}

fn fills_of(folder: &std::path::Path) -> Vec<(i64, i64, Side, i64, FillReason)> {
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    fills
        .iter()
        .map(|f| (f.ts, f.decision_ts, f.side, f.fill_price, f.reason))
        .collect()
}

fn events_of(folder: &std::path::Path) -> Vec<(i64, String, Option<u16>, String)> {
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    events
        .into_iter()
        .filter(|e| e.kind != "order")
        .map(|e| (e.ts, e.kind, e.leg, e.detail))
        .collect()
}

#[test]
fn a_range_entry_enters_at_the_first_second_its_condition_holds_and_not_at_all_when_it_never_does()
{
    let bench = Bench::examples();
    let ranged = one_leg_with_momentum(json!({ "type": "pct_down", "value": 10 }));
    let (folder, summary) = bench.run(&ranged, fields(DAY_1, DAY_2));
    assert_eq!(summary.unwrap().days_traded, 1);
    assert_eq!(
        fills_of(folder.path()),
        [
            (
                ms(DAY_1, time!(09:24:14)),
                ms(DAY_1, time!(09:24:13)),
                Side::Sell,
                9_130,
                FillReason::Entry
            ),
            (
                ms(DAY_1, time!(09:45:01)),
                ms(DAY_1, time!(09:45:00)),
                Side::Buy,
                9_530,
                FillReason::TimeExit
            ),
        ]
    );
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    let statuses: Vec<(Date, DayStatus, Option<i64>)> = days
        .iter()
        .map(|d| (d.date, d.status, d.first_entry_ts))
        .collect();
    assert_eq!(
        statuses,
        [
            (DAY_1, DayStatus::Traded, Some(ms(DAY_1, time!(09:24:13)))),
            (DAY_2, DayStatus::NoTrade, None),
        ]
    );
    let rising = one_leg_with_momentum(json!({ "type": "points_up", "value": 1_000 }));
    let (folder, _) = bench.run(&rising, fields(DAY_1, DAY_2));
    assert_eq!(fills_of(folder.path()), []);
}

#[test]
fn a_waiting_entry_with_at_is_refused_with_e_entry_window_and_simulates_nothing() {
    let bench = Bench::examples();
    let waiting = edited(|json| {
        json["legs"][0]["momentum"] = json!({ "type": "pct_down", "value": 10 });
    });
    let (folder, result) = bench.run(&waiting, fields(DAY_1, DAY_2));
    let Err(RunError::Invalid(issues)) = result else {
        panic!("the run was not refused: {result:?}");
    };
    let found: Vec<(&str, &str)> = issues.iter().map(|i| (i.code, i.path.as_str())).collect();
    assert_eq!(found, [("E_ENTRY_WINDOW", "/legs/0/momentum")]);
    assert_eq!(files_in(folder.path()), Vec::<String>::new());
}

#[test]
fn an_entry_at_a_second_not_captured_waits_at_most_a_minute_and_says_so() {
    let bench = Bench::examples();
    let (folder, _) = bench.run(&example(), fields(DAY_2, DAY_2));
    assert_eq!(
        events_of(folder.path())[0],
        (
            ms(DAY_2, time!(09:20:02)),
            "entry_delayed".to_string(),
            None,
            r#"{"seconds":2}"#.to_string()
        )
    );
    let early = edited(|json| json["timing"]["entry"]["at"] = Value::from("09:19:00"));
    let (folder, summary) = bench.run(&early, fields(DAY_2, DAY_2));
    assert_eq!(summary.unwrap().days_traded, 0);
    assert_eq!(fills_of(folder.path()), []);
    assert_eq!(
        events_of(folder.path()),
        [(
            ms(DAY_2, time!(09:19:00)),
            "entry_missed".to_string(),
            None,
            r#"{"within_seconds":60}"#.to_string()
        )]
    );
}

#[test]
fn an_entry_at_a_frame_with_an_atm_price_unknown_tries_again_at_the_next_frame() {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(&example(), fields(NO_ENTRY_PRICE, NO_ENTRY_PRICE));
    assert_eq!(summary.unwrap().days_traded, 1);
    let retried = ms(NO_ENTRY_PRICE, time!(09:20:01));
    let events = events_of(folder.path());
    assert_eq!(
        events[0],
        (
            retried,
            "entry_delayed".to_string(),
            None,
            r#"{"seconds":1}"#.to_string()
        )
    );
    assert!(
        events
            .iter()
            .all(|e| e.1 != "unresolved_leg" && e.1 != "skip_day")
    );
    let entries: Vec<(i64, Side)> = fills_of(folder.path())
        .into_iter()
        .filter(|fill| fill.4 == FillReason::Entry)
        .map(|fill| (fill.1, fill.2))
        .collect();
    assert_eq!(entries, [(retried, Side::Sell), (retried, Side::Sell)]);
}

fn unlisted_ce(json: &mut Value) {
    json["legs"][0]["strike"] = json!({ "type": "exact_strike", "strike_paise": 2_499_900 });
}

#[test]
fn an_unresolved_leg_skips_the_day_or_only_itself() {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(&edited(unlisted_ce), fields(NO_ENTRY_PRICE, NO_ENTRY_PRICE));
    assert_eq!(summary.unwrap().days_traded, 0);
    assert_eq!(fills_of(folder.path()), []);
    let at = ms(NO_ENTRY_PRICE, time!(09:20:00));
    assert_eq!(
        events_of(folder.path()),
        [
            (
                at,
                "unresolved_leg".to_string(),
                Some(0),
                r#"{"reason":"strike_not_listed"}"#.to_string()
            ),
            (at, "skip_day".to_string(), None, "{}".to_string()),
        ]
    );
    let others = edited(|json| {
        unlisted_ce(json);
        json["on_unresolved_leg"] = Value::from("skip_leg");
    });
    let (folder, _) = bench.run(&others, fields(NO_ENTRY_PRICE, NO_ENTRY_PRICE));
    assert_eq!(
        fills_of(folder.path()),
        [
            (
                ms(NO_ENTRY_PRICE, time!(09:20:01)),
                at,
                Side::Sell,
                9_790,
                FillReason::Entry
            ),
            (
                ms(NO_ENTRY_PRICE, time!(15:15:01)),
                ms(NO_ENTRY_PRICE, time!(15:15:00)),
                Side::Buy,
                9_030,
                FillReason::TimeExit
            ),
        ]
    );
}
