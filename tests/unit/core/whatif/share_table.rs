use super::*;
use crate::candles::support::{candle_fixtures, copied};
use crate::results::table::write_table;
use crate::whatif::held::tests::{rows, what_if};
use crate::whatif::share_days::share_days;
use crate::whatif::share_days::tests::lent;
use std::fs;
use time::macros::date;

const DAYS: [Date; 3] = [
    date!(2020 - 12 - 29),
    date!(2020 - 12 - 30),
    date!(2021 - 01 - 05),
];

type Row = (Date, &'static str, f64);

const FIRST: [Row; 2] = [
    (date!(2020 - 11 - 27), "RELIANCE", 0.11),
    (date!(2020 - 11 - 27), "HDFCBANK", 0.1),
];
const LATER: [Row; 2] = [
    (date!(2020 - 12 - 29), "RELIANCE", 0.12),
    (date!(2020 - 12 - 29), "TCS", 0.05),
];

fn lists(rows: &[Row]) -> WeightLists {
    WeightLists::of(
        rows.iter()
            .map(|(date, symbol, weight)| (*date, symbol.to_string(), *weight)),
    )
}

fn names() -> Names {
    let held = [
        ("RELIANCE", "RELIANCE"),
        ("TCS", "GONE"),
        ("HDFCBANK", "M&M"),
    ];
    Names::from(held.map(|(name, held)| (name.to_string(), held.to_string())))
}

struct World {
    root: tempfile::TempDir,
    folder: tempfile::TempDir,
}

impl World {
    fn lend(&self, dates: &[Date]) {
        let year = candle_fixtures().join("YEAR");
        lent::lend_shares(&year, self.root.path(), dates);
    }

    fn add(&self, lists: &WeightLists, stopped: bool) -> SharesAdded {
        self.add_by((lists, &names()), stopped)
    }

    fn add_by(&self, given: (&WeightLists, &Names), stopped: bool) -> SharesAdded {
        let held = rows();
        let place = (self.root.path(), Index::Nifty);
        add_share_days(self.folder.path(), place, held.tables(), given, &|| stopped).unwrap()
    }

    fn file(&self, mover: &str) -> Vec<u8> {
        fs::read(mover_file(self.folder.path(), mover)).unwrap()
    }

    fn at_once(&self, lists: &WeightLists, mover: &str) -> Vec<u8> {
        let held = rows();
        let place = (self.root.path(), Index::Nifty);
        let found = share_days(place, held.tables(), (lists, &names()), 1).unwrap();
        let file = self.folder.path().join("at_once.parquet");
        write_table(&file, &found.movers[mover]).unwrap();
        fs::read(file).unwrap()
    }
}

#[test]
fn a_table_with_a_day_added_is_the_one_made_at_once_and_a_later_list_makes_its_days_anew() {
    let world = World {
        root: copied(&what_if()),
        folder: tempfile::tempdir().unwrap(),
    };
    let first = lists(&FIRST);
    world.lend(&DAYS[..2]);
    let found = world.add(&first, false);
    assert_eq!(found.movers, ["HDFCBANK", "RELIANCE", BANKS]);
    assert!(
        found
            .movers
            .iter()
            .all(|mover| found.added[mover] == DAYS[..2])
    );
    assert_eq!(found.last_day, Some(DAYS[1]));
    assert!(found.left_out.iter().any(|(date, _)| *date == DAYS[2]));
    world.lend(&DAYS[2..]);
    assert!(world.add(&first, true).added.values().all(Vec::is_empty));
    let found = world.add(&first, false);
    assert!(
        found
            .movers
            .iter()
            .all(|mover| found.added[mover] == DAYS[2..])
    );
    for mover in &found.movers {
        assert_eq!(world.file(mover), world.at_once(&first, mover), "{mover}");
    }
    let nothing = world.add(&first, false);
    assert!(nothing.added.values().all(Vec::is_empty));
    assert_eq!(nothing.last_day, Some(DAYS[2]));

    let both = lists(&[&FIRST[..], &LATER[..]].concat());
    let found = world.add(&both, false);
    assert_eq!(found.movers, ["HDFCBANK", "RELIANCE", "TCS", BANKS]);
    assert_eq!(found.added["RELIANCE"], DAYS[1..]);
    assert_eq!(found.added["TCS"], DAYS);
    for mover in &found.movers {
        assert_eq!(world.file(mover), world.at_once(&both, mover), "{mover}");
    }
    let nothing = world.add(&both, false);
    assert!(nothing.added.values().all(Vec::is_empty), "{nothing:?}");
}

#[test]
fn a_share_that_was_missing_in_a_day_s_file_is_read_again_and_counts_once_it_has_prices() {
    let world = World {
        root: copied(&what_if()),
        folder: tempfile::tempdir().unwrap(),
    };
    let lists = lists(&FIRST);
    world.lend(&DAYS);
    let mut late = names();
    late.insert("HDFCBANK".to_string(), "NOT_YET".to_string());
    let found = world.add_by((&lists, &late), false);
    assert!(found.movers.iter().all(|mover| found.added[mover] == DAYS));
    let nothing = world.add_by((&lists, &late), false);
    assert!(nothing.added.values().all(Vec::is_empty), "{nothing:?}");
    let come = world.add(&lists, false);
    for (mover, days) in [("HDFCBANK", &DAYS[..]), (BANKS, &DAYS), ("RELIANCE", &[])] {
        assert_eq!(come.added[mover], days, "{mover}");
        assert_eq!(world.file(mover), world.at_once(&lists, mover), "{mover}");
    }
}

#[test]
fn a_day_without_a_price_is_read_again_among_the_last_thirty_alone() {
    let day = |at: i32| Date::from_julian_day(2_459_300 + at).unwrap();
    assert_eq!(first_read_again((0..100).map(day)), Some(day(70)));
    assert_eq!(first_read_again((0..7).map(day)), Some(day(0)));
    assert_eq!(first_read_again((0..0).map(day)), None);
    let lists = lists(&FIRST);
    let row = |at: i32, level: Option<f64>| MoverMinute {
        date: day(at),
        minute: 555,
        weight: Some(0.11),
        level,
    };
    let rows = [row(69, None), row(70, None), row(71, Some(100.0))];
    let held = Held::of("RELIANCE", &rows);
    let lacks = |at: i32| held.lacks(day(at), &lists, Some(day(70)));
    assert_eq!([69, 70, 71, 72].map(lacks), [false, true, false, true]);
}
