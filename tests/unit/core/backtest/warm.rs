use super::*;
use crate::archive::chain::columns::{Column, PriceField};
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{fixtures, named};
use crate::backtest::conditions::condition;
use crate::backtest::input::Extras;
use crate::backtest::support::{Bench, fields};
use crate::backtest::trials::{Trial, run_trials, trial_document};
use crate::clock::DaySource;
use crate::results::daily::DAILY_FILE;
use crate::results::fills::FILLS_FILE;
use crate::spec::values::{ParamValue, ParamValues};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::sync::Mutex;
use tempfile::tempdir;
use time::macros::date;

const NEWEST_FIRST: [Date; 5] = [
    date!(2026 - 10 - 29),
    date!(2026 - 09 - 15),
    date!(2026 - 09 - 01),
    date!(2026 - 08 - 31),
    date!(2026 - 08 - 27),
];

type Opened = Arc<Mutex<Vec<Date>>>;

#[derive(Clone)]
struct Counted {
    source: DaySource,
    opened: Opened,
}

impl Opens for Counted {
    type Day = DayColumns;
    fn open(&self, date: Date) -> Result<DayColumns, ClockError> {
        self.opened.lock().unwrap().push(date);
        assert_ne!(date, date!(2026 - 08 - 27), "a planted panic");
        self.source.open(date)
    }
}

fn counted() -> (Counted, Opened) {
    let opened = Opened::default();
    let source = Counted {
        source: DaySource {
            archive: fixtures().join("archive"),
            underlying: named("NIFTY"),
            columns: vec![Column::Price(PriceField::Ltp)],
            day_budget_bytes: 160 * 1024 * 1024,
        },
        opened: Arc::clone(&opened),
    };
    (source, opened)
}

#[derive(Debug)]
struct Needs {
    left: usize,
    taken: Vec<(Date, bool)>,
}

impl Warms<DayColumns> for Needs {
    fn short(&self) -> bool {
        self.left > 0
    }
    fn take(&mut self, date: Date, opened: &Result<Arc<DayColumns>, String>) {
        if self.left == 0 {
            return;
        }
        self.taken.push((date, opened.is_ok()));
        self.left -= 1;
    }
}

fn needing(lefts: &[usize]) -> Vec<Needs> {
    lefts
        .iter()
        .map(|left| Needs {
            left: *left,
            taken: Vec::new(),
        })
        .collect()
}

#[test]
fn the_walk_opens_each_warm_day_once_for_every_warmer_that_is_still_short() {
    for threads in [1, 3] {
        let (source, opened) = counted();
        let mut warmers = needing(&[1, 3, 2, 0]);
        let stop = AtomicBool::new(false);
        walk(&source, &NEWEST_FIRST, &mut warmers, threads, &stop).unwrap();
        let taken: Vec<_> = warmers.iter().map(|warmer| warmer.taken.clone()).collect();
        let [newest, missing, third, ..] = NEWEST_FIRST;
        let want = [
            vec![(newest, true)],
            vec![(newest, true), (missing, false), (third, true)],
            vec![(newest, true), (missing, false)],
            vec![],
        ];
        assert_eq!(taken, want, "{threads}");
        assert_eq!(*opened.lock().unwrap(), NEWEST_FIRST[..3], "{threads}");
    }
}

#[test]
fn a_walk_with_no_warmer_short_opens_nothing() {
    let (source, opened) = counted();
    let mut warmers = needing(&[0, 0]);
    walk(
        &source,
        &NEWEST_FIRST[..4],
        &mut warmers,
        2,
        &AtomicBool::new(false),
    )
    .unwrap();
    assert!(opened.lock().unwrap().is_empty());
}

#[test]
fn a_panicking_open_fails_the_walk_and_a_stop_ends_it() {
    let mut warmers = needing(&[5]);
    let failed = walk(
        &counted().0,
        &NEWEST_FIRST,
        &mut warmers,
        1,
        &AtomicBool::new(false),
    );
    assert!(
        matches!(failed, Err(RunError::DayFailed { date, .. }) if date == NEWEST_FIRST[4]),
        "{failed:?}"
    );
    let mut warmers = needing(&[5]);
    let stopped = walk(
        &counted().0,
        &NEWEST_FIRST,
        &mut warmers,
        1,
        &AtomicBool::new(true),
    );
    assert!(matches!(stopped, Err(RunError::Stopped)), "{stopped:?}");
}

fn days(n: &str) -> ParamValues {
    BTreeMap::from([("n".to_string(), ParamValue::Number(n.to_string()))])
}

#[test]
fn trials_that_warm_from_different_depths_each_run_as_a_run_of_their_own() {
    let level = "sma(bar(spot, \"1d\").close, param(\"n\")) > 0 and spot > 0";
    let document = condition(["09:15:00", "14:20:00"], level, 1, &[], |doc| {
        doc["parameters"] = json!({ "n": { "value": 1 } });
    });
    let bench = Bench::examples();
    let day = date!(2026 - 10 - 23);
    let fields = fields(day, day);
    let picks = ["1", "3", "5"].map(days);
    for threads in [1, 2] {
        let folders: Vec<_> = picks.iter().map(|_| tempdir().unwrap()).collect();
        let trials: Vec<Trial<'_>> = picks
            .iter()
            .zip(&folders)
            .map(|(values, folder)| Trial {
                values,
                folder: folder.path(),
            })
            .collect();
        let catalogue = bench.catalogue(&fields);
        let scratch = tempdir().unwrap();
        let input = bench.input(&document, fields, &catalogue, scratch.path());
        let stop = AtomicBool::new(false);
        let mut done = |_: usize, _: &_| {};
        run_trials(
            &input,
            &Extras::default(),
            &trials,
            threads,
            &mut |_| {},
            &mut done,
            &stop,
        )
        .unwrap();
        for (values, folder) in picks.iter().zip(&folders) {
            let alone = trial_document(&document, values).unwrap();
            let (own, _) = bench.run(&alone, fields);
            for file in [FILLS_FILE, DAILY_FILE] {
                assert_eq!(
                    fs::read(own.path().join(file)).unwrap(),
                    fs::read(folder.path().join(file)).unwrap(),
                    "{values:?} {file} on {threads} threads"
                );
            }
        }
        let entered = |folder: &tempfile::TempDir| fs::read(folder.path().join(FILLS_FILE));
        assert_ne!(entered(&folders[0]).unwrap(), entered(&folders[2]).unwrap());
    }
}
