#[path = "level_overall.rs"]
mod overall_levels;

use super::*;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::backtest::day::{DayOutcome, DayRun, DaySetup, Start};
use crate::backtest::input::AdminRows;
use crate::backtest::leg_risk::{bare, pct};
use crate::backtest::support::Bench;
use crate::backtest::vix::VixDay;
use crate::clock::unix_second;
use crate::results::fills::FillReason;
use crate::sim::fill::Model;
use crate::spec::levels::ONE;
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::series::{column_of, columns};
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::macros::{date, time};
use time::{Date, Time};

const DAY: Date = date!(2026 - 10 - 26);

type Steps = Vec<(u64, Option<i128>)>;

fn at(clock: Time) -> u64 {
    unix_second(DAY, clock)
}

fn paise(value: i64) -> Option<i128> {
    Some(i128::from(value) * ONE)
}

struct Recorded {
    levels: LevelsSince,
    outcome: DayOutcome,
}

impl Recorded {
    fn key(&self, key: &str) -> usize {
        let defs = self.levels.defs.as_ref().unwrap();
        defs.iter()
            .position(|def| def.key == key)
            .unwrap_or_else(|| panic!("no {key}"))
    }

    fn steps(&self, key: &str) -> Steps {
        let index = self.key(key);
        let steps = self.levels.steps.iter().filter(|step| step.key == index);
        steps.map(|step| (step.second, step.value)).collect()
    }

    fn mtm_at(&self, clock: Time) -> Option<f64> {
        let index = self.key("book:mtm");
        let position = self.levels.seconds.iter().position(|s| *s == at(clock))?;
        let (_, values) = self.levels.lines.iter().find(|(key, _)| *key == index)?;
        values[position]
    }

    fn exits(&self) -> Vec<(u64, u16, i64, FillReason)> {
        let fills = self.outcome.fills.iter();
        let exits = fills.filter(|fill| fill.reason != FillReason::Entry);
        exits
            .map(|fill| {
                (
                    (fill.ts / 1000) as u64,
                    fill.leg,
                    fill.fill_price,
                    fill.reason,
                )
            })
            .collect()
    }
}

fn day_run(document: &Document, recording: bool) -> (Option<LevelsSince>, DayOutcome) {
    let bench = Bench::examples();
    let document = resolve(document, &defaults(&document.parameters)).unwrap();
    let wanted: Vec<_> = columns(&document).into_iter().map(column_of).collect();
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let day = Arc::new(DayColumns::open(&bench.archive, nifty, DAY, &wanted).unwrap());
    let setup = DaySetup {
        document: &document,
        registry: &bench.registry,
        tables: AdminRows {
            sessions: &bench.sessions,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
        },
        brokerage: None,
        model: Model::NEXT_TOUCH,
        in_run: None,
        risk_free_rates: &[],
        prior_range: None,
        expressions: None,
        market_rows: &[],
        minute_rows: &[],
        entries_end: None,
    };
    let vix = VixDay::of(Some(Arc::clone(&day)));
    let mut run = DayRun::open(&setup, Arc::clone(&day), vix, Start::DAY).unwrap();
    if recording {
        run.record_levels();
    }
    let go = AtomicBool::new(false);
    run.step_to(at(time!(15:30:00)), &go).unwrap();
    let levels = run.take_levels();
    (levels, run.finish(&go).unwrap())
}

fn recorded(document: &Document) -> Recorded {
    let (levels, outcome) = day_run(document, true);
    Recorded {
        levels: levels.unwrap(),
        outcome,
    }
}

fn points(value: i64) -> Value {
    json!({ "type": "points", "value_paise": value })
}

fn trailed_call() -> Document {
    bare(|doc| {
        let risk = &mut doc["legs"][0]["risk"];
        risk["stop_loss"] = points(3_000);
        risk["target"] = points(2_000);
        risk["trailing"] = json!({ "x": points(900), "y": points(500) });
    })
}

fn overall(rules: Value) -> Document {
    bare(|doc| {
        let mut risk = json!({
            "stop_loss": null, "target": null, "trailing": null, "lock_and_trail": null,
            "daily_limits": null, "hybrid_stop_loss": null, "check_on": { "type": "ltp" }
        });
        for (key, value) in rules.as_object().unwrap() {
            risk[key] = value.clone();
        }
        doc["overall_risk"] = risk;
    })
}

#[test]
fn a_trailed_sold_call_steps_its_stop_once_and_keeps_its_target() {
    let found = recorded(&trailed_call());
    assert_eq!(
        found.steps("leg:0:stop"),
        [
            (at(time!(09:20:01)), paise(13_140)),
            (at(time!(09:24:12)), paise(12_640)),
            (at(time!(11:42:17)), None),
        ]
    );
    assert_eq!(
        found.steps("leg:0:target"),
        [
            (at(time!(09:20:01)), paise(8_140)),
            (at(time!(11:42:17)), None),
        ]
    );
    assert!(found.steps("leg:1:stop").is_empty());
    assert_eq!(
        found.exits()[0],
        (at(time!(11:42:17)), 0, 12_690, FillReason::Trail)
    );
}

#[test]
fn every_leg_and_the_book_have_their_definitions_from_the_open() {
    let found = recorded(&trailed_call());
    let defs = found.levels.defs.as_ref().unwrap();
    let keys: Vec<&str> = defs.iter().map(|def| def.key.as_str()).collect();
    assert_eq!(
        keys,
        [
            "book:mtm",
            "leg:0:stop",
            "leg:0:target",
            "leg:1:stop",
            "leg:1:target"
        ]
    );
    assert_eq!(defs[1].chart, LevelChart::Leg(0));
    assert_eq!(defs[1].role, LevelRole::Stop);
    assert_eq!(defs[0].chart, LevelChart::StrategyMtm);
    assert_eq!(defs[1].label, "ce_short stop");
}

#[test]
fn a_lock_with_no_stop_sets_the_stop_at_its_trigger_then_trails_it() {
    let document = bare(|doc| {
        doc["legs"][0]["risk"]["lock_and_trail"] = json!({
            "lock_at_paise": 900, "lock_profit_paise": 600,
            "trail_every_paise": 50, "trail_by_paise": 20
        });
    });
    let found = recorded(&document);
    assert_eq!(
        found.steps("leg:0:stop"),
        [
            (at(time!(09:24:12)), paise(9_520)),
            (at(time!(09:24:14)), paise(9_500)),
            (at(time!(09:45:01)), None),
        ]
    );
}

#[test]
fn breakeven_steps_the_other_legs_stop_to_its_entry() {
    let document = bare(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = pct(25);
        doc["leg_settings"]["trail_to_breakeven"] = json!({ "mode": "all_legs" });
    });
    let found = recorded(&document);
    assert_eq!(
        found.steps("leg:0:stop"),
        [
            (at(time!(09:20:01)), paise(12_675)),
            (at(time!(11:42:18)), None),
        ]
    );
    assert_eq!(
        found.steps("leg:1:stop"),
        [
            (at(time!(11:42:17)), paise(9_685)),
            (at(time!(14:00:00)), None),
        ]
    );
}

#[test]
fn a_cost_reentry_level_lasts_from_the_exit_to_the_reentry() {
    let document = bare(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = pct(25);
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 });
    });
    let found = recorded(&document);
    assert_eq!(
        found.steps("leg:0:reentry"),
        [
            (at(time!(11:42:17)), paise(10_140)),
            (at(time!(13:05:44)), None),
        ]
    );
    let reentered = Some(10_125 * ONE + ONE / 4 * 10_125);
    assert_eq!(
        found.steps("leg:0:stop"),
        [
            (at(time!(09:20:01)), paise(12_675)),
            (at(time!(11:42:18)), None),
            (at(time!(13:05:45)), reentered),
            (at(time!(15:15:01)), None),
        ]
    );
}

#[test]
fn momentum_draws_the_noted_price_and_its_trigger_until_the_entry() {
    let document = bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "10:00:00"] });
        doc["legs"][0]["momentum"] = json!({ "type": "points_down", "value": 100 });
    });
    let found = recorded(&document);
    assert_eq!(found.outcome.fills[1].ts / 1000, at(time!(09:24:13)) as i64);
    assert_eq!(found.outcome.fills[1].fill_price, 9_140);
    assert_eq!(
        found.steps("leg:0:noted"),
        [
            (at(time!(09:20:00)), paise(10_170)),
            (at(time!(09:24:12)), None),
        ]
    );
    assert_eq!(
        found.steps("leg:0:momentum"),
        [
            (at(time!(09:20:00)), paise(10_070)),
            (at(time!(09:24:12)), None),
        ]
    );
}

#[test]
fn a_runs_day_is_the_same_with_the_record_on_and_off() {
    let momentum = bare(|doc| {
        doc["legs"][0]["momentum"] = json!({ "type": "points_down", "value": 100 });
    });
    let stopped = overall(json!({
        "stop_loss": { "type": "mtm", "value_paise": -150_000 },
        "trailing": { "x_paise": 5_000, "y_paise": 2_000 }
    }));
    for document in [trailed_call(), momentum, stopped] {
        let (none, off) = day_run(&document, false);
        let (some, on) = day_run(&document, true);
        assert!(none.is_none());
        assert!(some.is_some());
        assert_eq!(on, off);
    }
}

#[test]
fn a_take_hands_on_only_what_came_since_the_last() {
    let bench = Bench::examples();
    let document = trailed_call();
    let wanted: Vec<_> = columns(&document).into_iter().map(column_of).collect();
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let day = Arc::new(DayColumns::open(&bench.archive, nifty, DAY, &wanted).unwrap());
    let setup = DaySetup {
        document: &document,
        registry: &bench.registry,
        tables: AdminRows {
            sessions: &bench.sessions,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
        },
        brokerage: None,
        model: Model::NEXT_TOUCH,
        in_run: None,
        risk_free_rates: &[],
        prior_range: None,
        expressions: None,
        market_rows: &[],
        minute_rows: &[],
        entries_end: None,
    };
    let vix = VixDay::of(Some(Arc::clone(&day)));
    let mut run = DayRun::open(&setup, Arc::clone(&day), vix, Start::DAY).unwrap();
    run.record_levels();
    let go = AtomicBool::new(false);
    run.step_to(at(time!(09:20:01)), &go).unwrap();
    let first = run.take_levels().unwrap();
    assert!(first.defs.is_some());
    assert_eq!(
        first.seconds,
        [
            at(time!(09:15:00)),
            at(time!(09:20:00)),
            at(time!(09:20:01))
        ]
    );
    run.step_to(at(time!(09:24:13)), &go).unwrap();
    let second = run.take_levels().unwrap();
    assert!(second.defs.is_none());
    assert_eq!(second.seconds, [at(time!(09:24:12)), at(time!(09:24:13))]);
    assert_eq!(second.steps.len(), 1);
    assert_eq!(second.lines[0].1.len(), 2);
    assert!(run.take_levels().unwrap().seconds.is_empty());
}
