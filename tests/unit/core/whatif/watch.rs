use super::*;
use crate::archive::chain::columns::{Column, PriceField};
use crate::candles::replay_day::CandleReplayDay;
use crate::whatif::errors::DayErrors;
use crate::whatif::how_many::paths_for;
use crate::whatif::judge::{self, Judged};
use crate::whatif::looking::{Asks, LaterDay};
use crate::whatif::paths::Dice;
use crate::whatif::start::tests::{Held, WithHoles, nifty};
use crate::whatif::whatif_days::LATER;
use crate::whatif::whatif_world::{World, ends_on, rule};
use std::collections::BTreeMap;

const LTP: Column = Column::Price(PriceField::Ltp);

fn under() -> Under {
    Under {
        version: "a rule, a form, a number of dice".to_string(),
        source: "FYERS".to_string(),
        sha256: "5e34".to_string(),
    }
}

fn read(held: &Held, date: Date) -> (CandleReplayDay, Vec<ChainFrame>) {
    let candles = held.world.candles();
    let read = CandleReplayDay::open_index_read(&candles, nifty(), date, &[LTP]);
    let (day, chain) = read.unwrap();
    (day, chain.unwrap().day.reading.frames)
}

#[test]
fn a_day_is_held_against_the_rule_and_the_paths_at_every_half_hour() {
    let held = Held::of(World::after_the_lock());
    let rules = rule(&[2025, 2026, 2027]);
    for (days_left, (date, expiry)) in [1, 0].into_iter().zip(LATER) {
        let later = LaterDay::of(Index::Nifty, date).unwrap();
        let start = held.asked(Asks::ToStartLater(later), (date, expiry));
        let (start, dialled) = (start.unwrap(), rules.for_day(date).unwrap());
        let (day, frames) = read(&held, date);
        let of = (Index::Nifty, &dialled as &dyn Dialled);
        let rows = watched((&day, &frames), &start, of, &under()).unwrap();
        let starts: Vec<u16> = rows.iter().map(|row| row.start).collect();
        assert_eq!(starts, (1..=12).map(|half| half * 30).collect::<Vec<u16>>());
        let is_its = |row: &Watched| (row.date, row.days_left) == (date, days_left);
        assert!(rows.iter().all(is_its) && rows.iter().all(|row| row.under == under()));

        let trading = held.ground.trading().going_on(expiry);
        let vix = start.known(&day, ends_on(date, 30)).unwrap().evening().vix;
        let evenings = BTreeMap::from([(trading.before(date).unwrap(), vix)]);
        let known = judge::Known {
            evenings: &evenings,
            ..held.ground.known(&trading)
        };
        let judged = Judged::read(start.day, &frames, &known).unwrap();
        for row in &rows {
            let found = row.found.as_ref().unwrap();
            let (minute, left) = (usize::from(row.start), 375 - usize::from(row.start));
            let second = ends_on(date, minute as u64);
            let errors: DayErrors = errors_at(&judged, [second].into_iter(), &[&dialled]);
            for (after, missed) in After::MARKED.into_iter().zip(found.missed) {
                let rows = errors.rows.iter().filter(|row| row.key.after == after);
                let rows: Vec<&Row> = rows.filter(|row| row.is_judged()).collect();
                let settled = days_left == 0 && (after == After::Close || left <= 60);
                assert_eq!(missed.is_none(), rows.is_empty() || settled, "{minute}");
                let Some(missed) = missed else { continue };
                let options: u32 = rows.iter().map(|row| row.options).sum();
                let mean = |of: usize| {
                    let sum: f64 = rows.iter().map(|row| row.errors[of]).sum();
                    sum / f64::from(options)
                };
                assert_eq!(missed.options, options);
                assert_eq!(
                    [missed.moves, missed.keeps, missed.rule],
                    [0, 1, 2].map(mean)
                );
            }
            let is_there = [left > 15, left > 60, true];
            assert_eq!(found.ends.map(|end| end.is_some()), is_there, "{minute}");
            let drawn = found.ends.map(|end| end.map_or(0, |end| end.of));
            assert_eq!(drawn[2], paths_for(start.behind.form, left), "{minute}");
        }

        let known = start.known(&day, ends_on(date, 30)).unwrap();
        let dice = Dice {
            seed: u64::from(date.to_julian_day().unsigned_abs()) * 4,
            paths: 4_600,
            least_past_days: 100,
        };
        let paths = paths(&known, &start.behind, &dialled, dice).unwrap();
        let level = |minute: u64| day.closes(ends_on(date, minute)).index.unwrap();
        let real = (level(90) / level(30)).ln();
        let moves = paths.spot(60).iter().zip(paths.spot(0));
        let moves = moves.map(|(then, now)| f64::from(then / now).ln());
        let under = moves.filter(|moved| *moved < real).count();
        let an_hour = rows[0].found.as_ref().unwrap().ends[1].unwrap();
        assert!(
            an_hour.under.abs_diff(under) <= 2,
            "{an_hour:?} and {under}"
        );
    }
}

#[test]
fn a_start_without_a_picture_keeps_its_reason_and_harms_no_other() {
    let held = Held::of(World::after_the_lock());
    let (date, expiry) = LATER[0];
    let later = LaterDay::of(Index::Nifty, date).unwrap();
    let start = held
        .asked(Asks::ToStartLater(later), (date, expiry))
        .unwrap();
    let (day, frames) = read(&held, date);
    let holes = WithHoles {
        whole: &day,
        missing: ends_on(date, 20)..ends_on(date, 28),
    };
    let rules = rule(&[2026]);
    let dialled = rules.for_day(date).unwrap();
    let rows = watched(
        (&holes, &frames),
        &start,
        (Index::Nifty, &dialled),
        &under(),
    )
    .unwrap();
    assert_eq!(rows[0].found, Err("minutes_missing".to_string()));
    assert_eq!((rows.len(), rows[0].start), (12, 30));
    assert!(rows[11].found.is_ok());
}

#[test]
fn the_days_read_while_the_engine_was_built_are_never_watched() {
    let shut = [
        date!(2026 - 08 - 31),
        date!(2026 - 10 - 27),
        date!(2026 - 12 - 22),
    ];
    assert!(shut.iter().all(|date| !is_watched(*date)));
    let open = [WATCHED_FROM, date!(2026 - 10 - 28), date!(2026 - 12 - 28)];
    assert!(open.iter().all(|date| is_watched(*date)));
}
