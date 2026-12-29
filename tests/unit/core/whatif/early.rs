use super::*;
use crate::whatif::size::tests::walks_of;
use crate::whatif::walk::tests::trading;
use time::macros::date;

const CLOSE: usize = 375;

#[test]
fn a_locked_day_is_never_read_nor_one_after_the_locks_end() {
    let why = |date: Date| why_not_read(Index::Nifty, date);
    let read = [
        date!(2017 - 05 - 02),
        date!(2023 - 12 - 29),
        date!(2025 - 01 - 01),
        date!(2026 - 08 - 31),
    ];
    assert_eq!(read.map(why), [None; 4]);
    let locked = [
        date!(2024 - 01 - 01),
        date!(2024 - 12 - 31),
        date!(2026 - 09 - 01),
        date!(2026 - 10 - 27),
        date!(2026 - 12 - 24),
    ];
    assert_eq!(locked.map(why), [Some("locked"); 5]);
    assert_eq!(why(date!(2026 - 12 - 28)), Some("never_judged"));
}

fn split(walks: &Walks, at: usize) -> (Walks, &Walk, Option<&[Walk]>) {
    let dates: Vec<Date> = walks.days().iter().map(|day| day.date).collect();
    let trading = trading(&dates);
    let mut before = Walks::default();
    for day in &walks.days()[..at] {
        before.add(day.clone(), &trading);
    }
    (before, &walks.days()[at], walks.week_before(at))
}

#[test]
fn a_share_rises_with_the_minutes_that_are_known_and_is_whole_at_thirty() {
    for weight in Weight::ASKED {
        let shares = STARTS.map(|at| weight.share(at));
        assert!(shares.is_sorted(), "{shares:?}");
        assert_eq!([weight.share(30), weight.share(200)], [1.0, 1.0]);
    }
    let at_five = Weight::ASKED.map(|weight| weight.share(5));
    let expected = [
        1.0,
        0.375,
        2.0 / 7.0,
        5.0 / 65.0 * 3.0,
        5.0 / 125.0 * 5.0,
        0.0,
    ];
    for (share, expected) in at_five.into_iter().zip(expected) {
        assert!((share - expected).abs() < 1e-12, "{share} {expected}");
    }
    let names = Weight::ASKED.map(Weight::name);
    let expected = [
        "as_it_is",
        "held_back_by_15",
        "held_back_by_30",
        "held_back_by_60",
        "held_back_by_120",
        "nothing",
    ];
    assert_eq!(names, expected);
}

#[test]
fn a_day_told_in_parts_is_the_day_told_as_a_whole() {
    let walks = walks_of(140, 12, |day, _, _| day);
    let (before, day, week) = split(&walks, 139);
    let formula = SizeFormula::made(&before, CLOSE, true).unwrap();
    let lately = formula.usual().lately(week.unwrap());
    let seen = early_seen(&before, (day, week), CLOSE).unwrap();
    assert_eq!(seen.iter().map(|seen| seen.at).collect::<Vec<_>>(), STARTS);
    for seen in seen {
        let vix = day.vix(seen.at).unwrap();
        let stand = Stand {
            logs: day.logs(),
            at: seen.at,
            vix,
            lately,
        };
        let whole = (formula.size(&stand) / vix).ln();
        assert!((seen.told.rest + seen.told.today - whole).abs() < 1e-12);
        let real = formula.came(day, (seen.at, CLOSE), vix);
        assert_eq!(seen.miss(1.0), real - seen.told.rest - seen.told.today);
        assert_eq!(
            (seen.date, seen.miss(0.0)),
            (day.date, real - seen.told.rest)
        );
    }
}

#[test]
fn the_part_of_today_is_the_day_so_far_and_the_rest_knows_nothing_of_it() {
    let walks = walks_of(140, 13, |day, _, _| day);
    let (before, day, week) = split(&walks, 139);
    let real = early_seen(&before, (day, week), CLOSE).unwrap();
    let vix = day.vix(100).map(|vix| 100.0 * vix);
    let moved = |from: usize| {
        let logs = day.logs().iter().enumerate();
        let logs = logs.map(|(at, log)| {
            let after = at.saturating_sub(from);
            Some((log + 0.004 * f64::from(u8::from(after % 2 == 1))).exp())
        });
        let day = Walk::of(day.date, &logs.collect::<Vec<_>>(), &[vix; 376], vix);
        early_seen(&before, (&day, week), CLOSE).unwrap()[0]
    };
    let (later, earlier) = (moved(5), moved(2));
    assert!((later.told.today - real[0].told.today).abs() < 1e-9);
    assert!(later.came > real[0].came + 1.0);
    assert!(earlier.told.today > real[0].told.today + 0.3, "{earlier:?}");
    for turned in [later, earlier] {
        assert!((turned.told.rest - real[0].told.rest).abs() < 1e-12);
    }
}

#[test]
fn on_made_days_four_moves_deserve_a_smaller_share_than_all() {
    let walks = walks_of(420, 11, |day, _, _| day);
    let places = 340..walks.days().len();
    let seen = places.flat_map(|at| {
        let (before, day, week) = split(&walks, at);
        early_seen(&before, (day, week), CLOSE).unwrap()
    });
    let at_five: Vec<EarlySeen> = seen.filter(|seen| seen.at == 5).collect();
    assert_eq!(at_five.len(), 80);
    let miss = |weight: Weight| -> f64 {
        let each = at_five.iter();
        each.map(|seen| seen.miss(weight.share(5)).abs()).sum()
    };
    let [as_it_is, held] = [Weight::AsItIs, Weight::Held(15.0)].map(miss);
    assert!(held < 0.9 * as_it_is, "{held} {as_it_is}");
}

#[test]
fn a_day_without_an_evening_before_it_or_with_too_little_left_is_not_asked() {
    let walks = walks_of(120, 16, |day, _, _| day);
    let (before, day, _) = split(&walks, 119);
    let spot: Vec<Option<f64>> = day.logs().iter().map(|log| Some(log.exp())).collect();
    let no_evening = Walk::of(day.date, &spot, &[Some(14.0); 376], None);
    let starts = |day: &Walk, close: usize| -> Vec<usize> {
        let seen = early_seen(&before, (day, None), close).unwrap();
        seen.iter().map(|seen| seen.at).collect()
    };
    assert_eq!(starts(&no_evening, CLOSE), [15, 20, 25, 30]);
    let short = Walk::of(day.date, &spot[..=45], &[Some(14.0); 46], Some(14.0));
    assert_eq!(starts(&short, CLOSE), [5, 10, 15]);
    assert_eq!(starts(day, 45), [5, 10, 15]);
    let few = walks_of(99, 17, |day, _, _| day);
    assert_eq!(early_seen(&few, (day, None), CLOSE), None);
}
