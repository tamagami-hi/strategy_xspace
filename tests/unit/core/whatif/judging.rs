use super::*;
use crate::whatif::behind::tests::{MadeDay, Played, REMEMBERS, RULE};
use crate::whatif::known::Evening;
use crate::whatif::looking::{Asks, DaysBefore};
use crate::whatif::price::tests::{Play, play};
use crate::whatif::spot::Minutes;
use crate::whatif::walk::Walk;
use std::path::Path;

const DICE: Dice = Dice {
    seed: 5,
    paths: 160,
    least_past_days: 1,
};

pub(crate) fn asked<R>(
    (play, today): (&Play, &MadeDay),
    form: Form,
    starts: &[usize],
    ask: impl FnMut(&Start<'_, Played<'_>>) -> R,
) -> Vec<Answered<R>> {
    let (world, table) = (&play.world, play.world.table());
    let timed = world.timed(today.day);
    let played = Played {
        made: today,
        timed: &timed,
    };
    let around = Around {
        known: world.around(),
        table: &table,
        recent: Path::new(""),
        asks: Asks::ToJudge,
    };
    let read = OneDay::with(&played, around, |_| {
        let yesterday = world.days.last().unwrap();
        let open = timed.hours.open - 24 * 60 * MINUTE;
        let closes = yesterday.logs.iter().zip(0_u64..);
        let closes = closes.map(|(log, at)| (open + at * MINUTE, log.exp()));
        let until = (yesterday.day.date, open, open + 375 * MINUTE);
        let minutes = [closes.collect(), Vec::new()].map(Minutes::of_closes);
        Ok(DaysBefore {
            evening: Evening {
                index: 25_000.0,
                vix: today.vix,
            },
            week: vec![Walk::along(until, [&minutes[0], &minutes[1]], None)],
        })
    });
    drawn(&read.unwrap(), (&RULE, DICE), (&[form], starts), ask)
}

#[test]
fn a_day_is_asked_at_twelve_half_hours_and_by_six_named_forms() {
    let starts = every_start();
    assert_eq!((starts.len(), starts[0], starts[11]), (12, 30, 360));
    let names = VARIANTS.map(form_name);
    let expected = [
        "plain_60",
        "plain_120",
        "keeps_one_size_60",
        "keeps_one_size_120",
        "remembers_60",
        "remembers_120",
    ];
    assert_eq!(names, expected);
}

#[test]
fn the_three_groups_of_india_vix_are_cut_by_the_days_before_alone() {
    let mut play = play(1);
    for (at, day) in play.world.days.iter_mut().enumerate() {
        day.vix = 10.0 + at as f64 / 10.0;
    }
    let table = play.world.table();
    let day = play.world.days[90].day.date;
    let limits = vix_limits(&table, day, 60);
    assert_eq!(limits, Some([1_300.0, 1_600.0]));
    let thirds = [1_299.0, 1_300.0, 1_599.0, 1_600.0].map(|vix| third_of(limits, vix));
    assert_eq!(thirds, [Some(0), Some(1), Some(1), Some(2)]);
    assert_eq!(vix_limits(&table, day, 91), None);
    assert_eq!(third_of(None, 1_300.0), None);
}

#[test]
fn each_start_draws_its_own_picture_and_a_start_after_the_close_is_not_asked() {
    let play = play(1);
    let found = asked((&play, &play.today), REMEMBERS, &[30, 285, 375], |start| {
        let from = (start.paths.from, start.way.column().minutes());
        (from, start.paths.count, start.limits.is_some())
    });
    let found: Vec<_> = found
        .iter()
        .map(|day| (day.start, day.found.clone()))
        .collect();
    let expected = [
        (30, Ok(((30, 346), 160, true))),
        (285, Ok(((285, 91), 160, true))),
    ];
    assert_eq!(found, expected);
}

#[test]
fn two_days_do_not_draw_by_the_same_dice() {
    let [one, next] = [date(4), date(5)].map(|date| dice_of(DICE, date));
    assert_ne!(one.seed, next.seed);
    assert_eq!((one.paths, dice_of(DICE, date(4))), (160, one));
}

fn date(day: u8) -> Date {
    Date::from_calendar_date(2022, time::Month::January, day).unwrap()
}
