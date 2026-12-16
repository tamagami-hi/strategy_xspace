#[path = "golden_seconds_replay.rs"]
mod golden_seconds_replay;
use super::books::{CALL_EXPR, PUT_EXPR, exits, premium_stop, shorts, with};
use super::condition_sides::{PUT_DAY, run, side};
use super::leg_risk::Row;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::backtest::day::{DayOutcome, DayRun, DaySetup, Start};
use crate::backtest::input::AdminRows;
use crate::backtest::level_book::{LevelMark, LevelsSince};
use crate::backtest::support::Bench;
use crate::backtest::vix::VixDay;
use crate::clock::unix_second;
use crate::sim::fill::Model;
use crate::spec::document::Document;
use crate::spec::expressions::{ExpressionDay, Expressions};
use crate::spec::levels::ONE;
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::series::{column_of, columns};
use serde_json::json;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use time::Time;
use time::macros::time;

const SEEKS: [Time; 5] = [
    time!(09:50:00),
    time!(10:00:00),
    time!(10:05:00),
    time!(10:20:01),
    time!(15:30:00),
];

type Steps = Vec<(u64, Option<i128>)>;

pub(super) fn at(clock: Time) -> u64 {
    unix_second(PUT_DAY, clock)
}

pub(super) fn paise(value: i64) -> Option<i128> {
    Some(i128::from(value) * ONE)
}

pub(super) struct Replayed {
    pub(super) levels: LevelsSince,
    pub(super) outcome: DayOutcome,
}

impl Replayed {
    pub(super) fn of(given: &Document) -> Self {
        Self::with(given, Model::NEXT_TOUCH)
    }

    pub(super) fn with(given: &Document, model: Model) -> Self {
        let bench = Bench::sides();
        let document = resolve(given, &defaults(&given.parameters)).unwrap();
        let wanted: Vec<_> = columns(&document).into_iter().map(column_of).collect();
        let nifty = Underlying::from_name("NIFTY").unwrap();
        let day = Arc::new(DayColumns::open(&bench.archive, nifty, PUT_DAY, &wanted).unwrap());
        let state = Expressions::of(&document).unwrap().map(Mutex::new);
        let setup = DaySetup {
            document: &document,
            registry: &bench.registry,
            tables: AdminRows {
                sessions: &bench.sessions,
                lot_sizes: &bench.lot_sizes,
                charges: &bench.charges,
                holidays: &[],
                ticks: &[],
            },
            brokerage: None,
            model,
            in_run: None,
            risk_free_rates: &[],
            prior_range: None,
            expressions: state.as_ref().map(|state| ExpressionDay {
                state,
                sessions_per_year: Err(crate::calendar::market::Unannualised::NoSessions),
            }),
            market_rows: &[],
            minute_rows: &[],
            entries_end: None,
            pricing: None,
            ticks: None,
        };
        let vix = VixDay::of(Some(Arc::clone(&day)));
        let mut replay = DayRun::open(&setup, Arc::clone(&day), vix, Start::DAY).unwrap();
        replay.record_levels();
        let go = AtomicBool::new(false);
        let mut levels = LevelsSince::default();
        for seek in SEEKS {
            replay.step_to(at(seek), &go).unwrap();
            let taken = replay.take_levels().unwrap();
            levels.defs = levels.defs.or(taken.defs);
            levels.seconds.extend(taken.seconds);
            levels.steps.extend(taken.steps);
            levels.marks.extend(taken.marks);
        }
        let outcome = replay.finish(&go).unwrap();
        Self { levels, outcome }
    }

    pub(super) fn fills(&self) -> Vec<Row> {
        let fills = self.outcome.fills.iter();
        let row = |f: &crate::results::fills::Fill| {
            (f.ts, f.decision_ts, f.leg, f.side, f.fill_price, f.reason)
        };
        fills.map(row).collect()
    }

    pub(super) fn steps(&self, key: &str) -> Steps {
        let defs = self.levels.defs.as_ref().unwrap();
        let index = defs.iter().position(|def| def.key == key);
        let index = index.unwrap_or_else(|| panic!("no {key}"));
        let steps = self.levels.steps.iter().filter(|step| step.key == index);
        steps.map(|step| (step.second, step.value)).collect()
    }
}

fn stopped_put_then_call() -> Document {
    shorts(
        side(PUT_EXPR, &["pe_short"]),
        side(CALL_EXPR, &["ce_short"]),
        |doc| doc["overall_risk"] = premium_stop(10),
    )
}

fn own_exits(strategy: bool) -> Document {
    let put = with(side(PUT_EXPR, &["pe_short"]), "max_entries", json!(1));
    let put = with(put, "exit_conditions", exits("time >= 10:00:00"));
    shorts(put, side(CALL_EXPR, &["ce_short"]), |doc| {
        if strategy {
            doc["exit_conditions"] = exits("time >= 10:30:00");
        }
    })
}

#[test]
fn a_per_side_day_replayed_in_steps_gives_its_run_s_fills() {
    for document in [stopped_put_then_call(), own_exits(false), own_exits(true)] {
        let replayed = Replayed::of(&document);
        let wanted = run(&document, PUT_DAY, PUT_DAY);
        assert_eq!(replayed.fills(), wanted);
        assert!(wanted.len() >= 4, "{wanted:?}");
    }
}

#[test]
fn the_replay_draws_each_side_s_cycle_on_the_day_s_mtm() {
    let replayed = Replayed::of(&stopped_put_then_call());
    let (put, call) = (10_780 * 65, 9_495 * 65);
    let realised = -(12_300 - 10_780) * 65;
    let tenth = |premium: i64| i128::from(premium) * ONE / 10;
    let (stopped, ended) = (at(time!(10:05)), at(time!(15:15:01)));
    assert_eq!(
        replayed.steps("book:base"),
        [
            (at(time!(09:50:01)), paise(0)),
            (stopped, None),
            (at(time!(10:20:01)), paise(realised)),
            (ended, None),
        ]
    );
    assert_eq!(
        replayed.steps("book:stop"),
        [
            (at(time!(09:50:01)), Some(-tenth(put))),
            (stopped, None),
            (
                at(time!(10:20:01)),
                Some(i128::from(realised) * ONE - tenth(call))
            ),
            (ended, None),
        ]
    );
    let marks: Vec<(u64, LevelMark)> = replayed.levels.marks.clone();
    assert_eq!(
        marks,
        [
            (
                at(time!(09:50)),
                LevelMark::Entry {
                    side: 0,
                    legs: vec![0]
                }
            ),
            (
                stopped,
                LevelMark::Spent {
                    side: 0,
                    why: "book_ended"
                }
            ),
            (
                at(time!(10:20)),
                LevelMark::Entry {
                    side: 1,
                    legs: vec![1]
                }
            ),
        ]
    );
}

#[test]
fn each_side_s_book_is_named_while_it_is_open_and_one_shared_book_names_none() {
    let replayed = Replayed::of(&stopped_put_then_call());
    let (stopped, ended) = (at(time!(10:05)), at(time!(15:15:01)));
    assert_eq!(
        replayed.steps("book:side"),
        [
            (at(time!(09:50:01)), paise(0)),
            (stopped, None),
            (at(time!(10:20:01)), paise(1)),
            (ended, None),
        ]
    );
    let shared = Replayed::of(&shorts(
        side(PUT_EXPR, &["pe_short"]),
        side(CALL_EXPR, &["ce_short"]),
        |doc| {
            doc["entry"]["books"] = json!("shared");
            doc["overall_risk"] = premium_stop(10);
        },
    ));
    let defs = shared.levels.defs.as_ref().unwrap();
    assert!(defs.iter().any(|def| def.key == "book:base"));
    assert!(defs.iter().all(|def| def.key != "book:side"));
}

#[test]
fn a_side_s_exit_is_live_only_while_its_own_legs_are_open() {
    let replayed = Replayed::of(&own_exits(false));
    let (opened, closed) = (at(time!(09:50:01)), at(time!(10:05)));
    let own = [
        (at(time!(09:15)), Some(0)),
        (opened, Some(1)),
        (closed, Some(0)),
    ];
    assert_eq!(replayed.steps("side_exit:0:0:0:live"), own);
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
            (at(time!(10:00)), LevelMark::Exit { index: 0 }),
            (
                closed,
                LevelMark::Spent {
                    side: 0,
                    why: "max_entries"
                }
            ),
            (
                at(time!(10:20)),
                LevelMark::Entry {
                    side: 1,
                    legs: vec![1]
                }
            ),
        ]
    );
    let both = Replayed::of(&own_exits(true));
    assert_eq!(both.steps("side_exit:0:1:0:live"), own);
    assert_eq!(
        both.steps("exit:0:0:live"),
        [
            (at(time!(09:15)), Some(0)),
            (opened, Some(1)),
            (closed, Some(0)),
            (at(time!(10:20:01)), Some(1)),
            (at(time!(10:30:01)), Some(0)),
        ]
    );
}

fn condition_of(replayed: &Replayed, key: &str) -> Option<String> {
    let defs = replayed.levels.defs.as_ref().unwrap();
    let found = defs.iter().find(|def| def.key == key);
    found
        .unwrap_or_else(|| panic!("no {key}"))
        .condition
        .clone()
}

#[test]
fn a_side_s_own_exit_is_named_by_its_side_and_the_strategy_s_exits_as_before() {
    let both = Replayed::of(&own_exits(true));
    assert_eq!(condition_of(&both, "entry:1:0:holds").unwrap(), "entry:1");
    assert_eq!(condition_of(&both, "exit:0:0:holds").unwrap(), "exit:0");
    let own = "side_exit:0:1:0:holds";
    assert_eq!(condition_of(&both, own).unwrap(), "side_exit:0:1");
    let defs = both.levels.defs.as_ref().unwrap();
    assert!(defs.iter().all(|def| !def.key.starts_with("exit:1:")));
}

const LADDER: &str = r#"straddle("atm") crosses_above 1.02 * first_known(ema(straddle("atm"), 5), ema(straddle("atm"), 3))"#;

#[test]
fn one_ladder_read_by_a_side_s_exit_and_another_side_s_entry_keeps_its_text_under_each() {
    let put = with(
        side(PUT_EXPR, &["pe_short"]),
        "exit_conditions",
        exits(LADDER),
    );
    let replayed = Replayed::of(&shorts(put, side(LADDER, &["ce_short"]), |_| {}));
    let defs = replayed.levels.defs.as_ref().unwrap();
    let def = |key: &str| defs.iter().find(|def| def.key == key).unwrap();
    let (entry, exit) = (def("entry:1:0:right"), def("side_exit:0:0:0:right"));
    assert_eq!(entry.condition.as_deref(), Some("entry:1"));
    assert_eq!(exit.condition.as_deref(), Some("side_exit:0:0"));
    assert_eq!(entry.label, exit.label);
    for at in 0..2 {
        let rung = |owner: &str| def(&format!("{owner}:rung:{at}")).clone();
        let (read, trailed) = (rung("entry:1:0:right"), rung("side_exit:0:0:0:right"));
        assert_eq!(read.label, trailed.label);
        assert_eq!(read.chart, trailed.chart);
        assert_eq!(trailed.condition.as_deref(), Some("side_exit:0:0"));
    }
}

#[test]
fn an_edge_met_while_its_own_side_s_legs_close_is_spent_as_a_leg_open() {
    let rises = "(time >= 09:50:00 and time < 09:50:01) or time >= 10:00:00";
    let put = with(
        side(rises, &["pe_short"]),
        "exit_conditions",
        exits("time >= 10:00:00 and time < 10:05:00"),
    );
    let replayed = Replayed::of(&shorts(
        put,
        side("time >= 10:20:00", &["ce_short"]),
        |_| {},
    ));
    let closing = at(time!(10:00));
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
                closing,
                LevelMark::Spent {
                    side: 0,
                    why: "leg_open"
                }
            ),
            (closing, LevelMark::Exit { index: 0 }),
            (
                at(time!(10:20)),
                LevelMark::Entry {
                    side: 1,
                    legs: vec![1]
                }
            ),
        ]
    );
}
