use super::*;
use crate::whatif::behind::tests::{MadeDay, Played, REMEMBERS, RULE};
use crate::whatif::known::Evening;
use crate::whatif::looking::{Asks, DaysBefore};
use crate::whatif::price::tests::{Play, play};
use crate::whatif::seen::day_seen;
use crate::whatif::spot::Minutes;
use crate::whatif::ten::{KeptPicture, ten_seen};
use crate::whatif::walk::Walk;
use std::path::Path;

const DICE: Dice = Dice {
    seed: 5,
    paths: 160,
    least_past_days: 1,
};

pub(crate) fn asked<R>(
    of: (&Play, &MadeDay),
    form: Form,
    starts: &[usize],
    ask: impl FnMut(&Start<'_, Played<'_>>) -> R,
) -> Vec<Answered<R>> {
    asked_by(Asks::ToJudge, of, (form, starts), ask)
}

fn asked_by<R>(
    asks: Asks<'_>,
    (play, today): (&Play, &MadeDay),
    (form, starts): (Form, &[usize]),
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
        asks,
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
            recorded: None,
        })
    });
    drawn(&read.unwrap(), (&RULE, DICE), (&[form], starts), ask)
}

#[test]
fn a_day_is_asked_at_twelve_half_hours_and_by_five_named_forms() {
    let starts = every_start();
    assert_eq!((starts.len(), starts[0], starts[11]), (12, 30, 360));
    let names = VARIANTS.map(form_name);
    let expected = [
        "plain_60",
        "every_day_60",
        "whole_day",
        "like_120",
        "like_60",
    ];
    assert_eq!(names, expected);
}

#[test]
fn the_forms_with_a_mark_of_their_own_are_found_by_name_and_are_never_among_the_five() {
    let names = WITH_A_LIKE_SMILE.map(form_name);
    let expected = ["whole_day_with_a_like_smile", "like_60_with_a_like_smile"];
    assert_eq!(names, expected);
    let expected = [
        "whole_day_by_its_own_clock",
        "like_60_by_its_own_clock",
        "whole_day_with_a_like_smile_by_its_own_clock",
        "like_60_with_a_like_smile_by_its_own_clock",
    ];
    assert_eq!(BY_ITS_OWN_CLOCK.map(form_name), expected);
    assert_eq!(
        form_name(WITH_A_LIKE_MORNING),
        "whole_day_with_a_like_morning"
    );
    let named = || WITH_A_LIKE_SMILE.into_iter().chain(BY_ITS_OWN_CLOCK);
    let named = || named().chain([WITH_A_LIKE_MORNING]);
    for form in VARIANTS.into_iter().chain(named()) {
        assert_eq!(form_named(&form_name(form)), Some(form));
    }
    assert!(named().all(|form| !VARIANTS.contains(&form)));
    assert_eq!(form_named("whole_day_120"), None);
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
fn a_calm_a_middle_and_a_nervous_day_come_out_as_such_wherever_a_group_is_asked() {
    let levels = [13.0, 16.0, 20.0];
    let mut play = play(1);
    for (at, day) in play.world.days.iter_mut().enumerate() {
        day.vix = 12.0 + (at % 9) as f64;
    }
    let of = |level: f64| {
        let today = MadeDay {
            vix: level,
            ..play.today.clone()
        };
        let mut kept = None;
        let found = asked((&play, &today), REMEMBERS, &[30, 150], |start| {
            assert_eq!(start.limits, Some([1_400.0, 1_700.0]));
            let seen = day_seen(start).unwrap().third;
            let ten = kept.as_ref().map(|kept| ten_seen(kept, start).unwrap());
            kept.get_or_insert_with(|| KeptPicture::of(start));
            (seen, ten.map(|ten| ten.third))
        });
        let found = found.into_iter().map(|day| day.found.unwrap());
        found.collect::<Vec<_>>()
    };
    let third = |at: usize| [(Some(at), None), (Some(at), Some(Some(at)))];
    assert_eq!(levels.map(of), [third(0), third(1), third(2)]);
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

#[test]
fn a_day_with_holes_is_judged_as_it_is_and_looked_at_only_while_a_tenth_is_missing() {
    let play = play(1);
    let found = |asks: Asks<'_>, untold: Vec<usize>, starts: &[usize]| {
        let today = MadeDay {
            untold,
            ..play.today.clone()
        };
        let found = asked_by(asks, (&play, &today), (REMEMBERS, starts), |start| {
            start.known.minutes_missing()
        });
        let found = found.into_iter().map(|answered| answered.found);
        found.collect::<Vec<Result<usize, String>>>()
    };
    let refused = || Err("minutes_missing".to_string());
    let look = |untold: Vec<usize>, starts: &[usize]| found(Asks::ToLook, untold, starts);
    assert_eq!(look(vec![], &[60]), [Ok(0)]);
    assert_eq!(look((10..16).collect(), &[60, 75]), [Ok(6), Ok(6)]);
    assert_eq!(look((10..17).collect(), &[60, 90]), [refused(), Ok(7)]);
    assert_eq!(look((40..47).collect(), &[90, 120]), [refused(), Ok(7)]);
    assert_eq!(look((10..13).collect(), &[30, 29]), [Ok(3), refused()]);
    let judged = found(Asks::ToJudge, (10..40).collect(), &[60]);
    assert_eq!(judged, [Ok(30)]);
}
