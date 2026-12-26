use super::tests::{logs, on};
use super::*;
use crate::archive::chain::columns::Side;
use crate::whatif::behind::Run;
use crate::whatif::behind::tests::RULE;
use crate::whatif::form::Way;
use crate::whatif::price::tests::{Play, play};
use crate::whatif::price::{Contract, Pricer};
use time::macros::date;

pub(super) fn day(date: Date, sized: bool, gap: bool) -> Wanted {
    Wanted::Day { date, sized, gap }
}

#[test]
fn a_named_day_is_laid_on_the_start_as_it_was_or_sized_with_its_gap_as_the_first_move() {
    let Play { mut world, today } = play(1);
    world.days[20].vix = 28.0;
    world.days[21].vix = 20.0;
    world.days[21].climbs = 0.4;
    let evening = *world.days[20].logs.last().unwrap();
    for log in &mut world.days[21].logs {
        *log -= 0.03;
    }
    let (date, then) = (world.days[21].day.date, world.days[21].logs.clone());
    let from = 60;
    on(&world, &today, from, |adds| {
        let start = today.logs[from];
        let vix = 20.0 * (0.4 * from as f64 / 375.0).exp();
        for (sized, gap) in [(false, false), (true, false), (false, true), (true, true)] {
            let added = adds.line(day(date, sized, gap)).unwrap();
            assert_eq!(added.reached_by, None);
            let line = logs(&added.line.spots().path(0));
            let (times, first) = match sized {
                true => (14.0 / vix, 14.0 / 28.0),
                false => (1.0, 1.0),
            };
            let opened = f64::from(u8::from(gap)) * first * (then[0] - evening);
            for minute in 1..=315 {
                let moved = opened + times * (then[from + minute] - then[from]);
                let off = line[minute] - start - moved;
                assert!(off.abs() < 1e-5, "{sized} {gap} {minute}: {off}");
            }
        }
    });
}

#[test]
fn on_a_named_day_volatility_follows_the_rule_alone() {
    let Play { world, today } = play(1);
    let date = world.days[21].day.date;
    on(&world, &today, 130, |adds| {
        let line = adds.line(day(date, false, false)).unwrap().line;
        let run = Run { from: 130, to: 240 };
        let told = adds
            .behind
            .told(run, &RULE, adds.known.evening().vix)
            .unwrap();
        let cut = adds.known.cut();
        for minute in [1, 60, 110] {
            let moved = (f64::from(line.spot(minute)[0]) / cut.moment.index).ln();
            let told = &told[minute - 1][Way::of(0.0, moved) as usize];
            let expected = told.height(cut.height, cut.tilt, moved);
            let found = f64::from(line.height(minute)[0]);
            assert!(
                (found / expected - 1.0).abs() < 1e-4,
                "{minute}: {found} {expected}"
            );
        }
    });
}

#[test]
fn a_named_day_s_missing_minutes_have_no_level_and_what_came_after_them_has() {
    let Play { mut world, today } = play(1);
    world.days[21].untold = (100..=145).collect();
    let date = world.days[21].day.date;
    on(&world, &today, 60, |adds| {
        let line = adds.line(day(date, false, false)).unwrap().line;
        let levels = line.spots().path(0);
        let unknown = |minute: usize| (40..=85).contains(&minute);
        for (minute, level) in levels.iter().enumerate() {
            assert_eq!(level.is_nan(), unknown(minute), "{minute}");
        }
        let pricer = Pricer::new(adds.known, adds.behind, &line, &RULE).unwrap();
        let put = pricer.contract(Contract {
            side: Side::Put,
            strike: 25_000.0,
        });
        for (minute, price) in put.values.iter().enumerate() {
            assert_eq!(price.is_nan(), unknown(minute), "{minute}");
        }
    });
}

#[test]
fn a_named_day_ends_where_today_s_exchange_would_halt() {
    let Play { mut world, today } = play(1);
    for (at, log) in world.days[21].logs.iter_mut().enumerate().skip(100) {
        *log -= 0.004 * (at.min(150) - 100) as f64;
    }
    let date = world.days[21].day.date;
    on(&world, &today, 60, |adds| {
        let levels = adds
            .line(day(date, false, false))
            .unwrap()
            .line
            .spots()
            .path(0);
        let ends = levels.iter().position(|level| level.is_nan()).unwrap();
        assert!(levels[ends - 1] <= 22_500.0 && levels[ends - 2] > 22_500.0);
        assert!(levels[ends..].iter().all(|level| level.is_nan()));
    });
}

#[test]
fn a_named_day_must_lie_before_the_start_and_be_held_whole_enough() {
    let Play { mut world, today } = play(1);
    world.days[21].untold = vec![60];
    world.days[23].untold = vec![375];
    let dates: Vec<Date> = world.days.iter().map(|day| day.day.date).collect();
    let next = today.day.date.next_day().unwrap();
    on(&world, &today, 60, |adds| {
        let refused = |wanted| adds.line(wanted).err().map(NoLine::name);
        for date in [today.day.date, next] {
            assert_eq!(refused(day(date, true, true)), Some("day_after_the_start"));
        }
        assert_eq!(
            refused(day(date!(2024 - 06 - 04), true, true)),
            Some("day_after_the_start")
        );
        assert_eq!(
            refused(day(date!(2020 - 03 - 23), true, true)),
            Some("unread")
        );
        assert_eq!(refused(day(dates[21], false, false)), Some("unread"));
        assert_eq!(refused(day(dates[22], false, true)), None);
        assert_eq!(refused(day(dates[24], false, false)), None);
        assert_eq!(refused(day(dates[24], false, true)), Some("unread"));
        assert_eq!(refused(day(dates[0], false, true)), Some("unread"));
    });
}
