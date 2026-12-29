use super::*;
use crate::whatif::behind::Form;
use crate::whatif::behind::tests::{MadeDay, RULE, World, left, made_day};
use crate::whatif::days::Day;
use crate::whatif::judge::Timed;
use crate::whatif::judging::{LIKE_AN_HOUR, WHOLE};
use crate::whatif::made::weekdays;
use crate::whatif::paths::paths;
use crate::whatif::paths::tests::DICE;
use crate::whatif::walk::tests::Bell;
use time::macros::date;

pub(crate) const TODAY: usize = 130;
const FROM: usize = 30;
const SEED: u64 = 9;
const TURNS: usize = 60;

const FIRST: Date = date!(2022 - 01 - 03);

pub(crate) fn a_market(night: impl Fn(usize, &[f64]) -> f64) -> World {
    a_market_that_turns(0.0, night)
}

fn a_market_that_turns(turns: f64, night: impl Fn(usize, &[f64]) -> f64) -> World {
    a_market_from(FIRST, turns, night)
}

pub(crate) fn a_market_from(
    first: Date,
    turns: f64,
    night: impl Fn(usize, &[f64]) -> f64,
) -> World {
    let (dates, mut bell) = (weekdays(first, 160), Bell::new(31));
    let mut days: Vec<MadeDay> = Vec::new();
    for at in 0..=TODAY + 1 {
        let lively = (0.5 * bell.drawn()).exp();
        let days_left = 1 - at % 2;
        let day = left(dates[at], dates[at + days_left], days_left);
        let mut made = made_day(day, &mut bell, (lively, 0.0, 0.1));
        if turns > 0.0 {
            let (turned, times) = (made.logs[TURNS], (turns * bell.drawn()).exp());
            let rest = made.logs[TURNS..].iter_mut();
            rest.for_each(|log| *log = turned + times * (*log - turned));
        }
        if let Some(before) = days.last() {
            let gap = before.logs[375] + night(at, &before.logs) - made.logs[0];
            made.logs.iter_mut().for_each(|log| *log += gap);
        }
        days.push(made);
    }
    let away = days[TODAY].logs[0] - 25_000.0_f64.ln();
    for log in days.iter_mut().flat_map(|day| &mut day.logs) {
        *log -= away;
    }
    World::of(&dates, days)
}

pub(crate) fn on(world: &World, form: Form) -> (Known, Behind, Tomorrow) {
    let today = &world.days[TODAY];
    let known = world.known(today, FROM);
    let behind = world.behind(today.day, form);
    let next = Day {
        date: world.days[TODAY + 1].day.date,
        expiry: today.day.expiry,
        days_left: 0,
    };
    let around = world.around();
    let timed = Timed::as_known_on(today.day.date, next, &around).unwrap();
    let table = world.table();
    let tomorrow = behind.tomorrow((next, &timed), (&table, &around), &[]);
    let tomorrow = Tomorrow::of(tomorrow.unwrap(), &known, &RULE, 1).unwrap();
    (known, behind, tomorrow)
}

fn drawn(world: &World, form: Form, night: NightForm) -> (DayOn, Nights, Paths) {
    let (known, behind, tomorrow) = on(world, form);
    let drawn = paths(&known, &behind, &RULE, DICE).unwrap();
    let nights = nights_before(&behind);
    let nights = Nights::of(&nights, NightKind::Ordinary, 0.12, 1).unwrap();
    let around = (&known, &behind, &drawn);
    let on = over_night(around, (&tomorrow, &nights), (night, SEED));
    (on, nights, drawn)
}

fn a_hundredth(at: usize, _: &[f64]) -> f64 {
    f64::from(at as u32) / 10_000.0
}

#[test]
fn a_past_night_goes_from_the_last_index_to_twenty_past_nine_and_knows_its_kind() {
    let world = a_market(a_hundredth);
    let behind = world.behind(world.days[TODAY].day, WHOLE);
    let nights = nights_before(&behind);
    assert_eq!(nights.len(), TODAY - 1);
    let count = |kind: NightKind| nights.iter().filter(|night| night.kind == kind).count();
    let kinds = NightKind::ALL.map(count);
    assert_eq!(kinds, [104, 25, 0]);
    for (at, night) in nights.iter().enumerate() {
        let [evening, morning] = [at, at + 1].map(|day| &world.days[day]);
        let by_hand = morning.logs[OPENS] - evening.logs[375];
        assert!((night.moved - by_hand).abs() < 1e-5, "{at}");
        assert_eq!(night.evening, evening.day.date);
        assert!((night.vix * 100.0 - evening.vix).abs() < 0.006);
    }
}

#[test]
fn a_kind_with_few_nights_borrows_the_weekends_brought_to_its_own_size() {
    let of = |kind: NightKind, count: usize, moved: f64| {
        (0..count).map(move |at| NightThen {
            evening: Date::MIN,
            kind,
            moved: moved * [1.0, -1.0][at % 2],
            vix: 0.12,
            next: 0,
            like: [0.0; 3],
        })
    };
    let all: Vec<NightThen> = of(NightKind::Weekend, 120, 0.004)
        .chain(of(NightKind::Holiday, 20, 0.006))
        .chain(of(NightKind::Ordinary, 5, 0.001))
        .collect();
    let of = |kind: NightKind| Nights::of(&all, kind, 0.12, 100).unwrap();
    let [ordinary, weekend, holiday] = NightKind::ALL.map(of);
    assert_eq!((weekend.lent_by, weekend.times), (NightKind::Weekend, 1.0));
    assert_eq!(holiday.lent_by, NightKind::Weekend);
    assert!((holiday.times - 1.5).abs() < 1e-12);
    assert_eq!(
        (ordinary.lent_by, ordinary.times),
        (NightKind::Weekend, 1.0)
    );
    assert_eq!(holiday.nights.len(), 120);
    for (lent, moved) in [(&weekend, 0.004), (&holiday, 0.006), (&ordinary, 0.001)] {
        assert!((lent.largest.unwrap() - moved / 0.12).abs() < 1e-12);
    }
    let weekends = &all[..120];
    let holiday = Nights::of(weekends, NightKind::Holiday, 0.12, 100).unwrap();
    assert_eq!(holiday.largest, None);
}

#[test]
fn a_path_takes_one_night_by_the_india_vix_of_its_own_close_and_opens_there() {
    let mut world = a_market(a_hundredth);
    for (at, day) in world.days.iter_mut().enumerate() {
        day.climbs = (at % 5) as f64 / 10.0 - 0.2;
    }
    for form in [WHOLE, LIKE_AN_HOUR] {
        let (on, nights, drawn) = drawn(&world, form, NightForm::Plain);
        let last = drawn.minutes() - 1;
        let mut different = Vec::new();
        for path in 0..drawn.count {
            let then = &nights.nights[on.taken[path] as usize];
            assert_eq!(then.kind, NightKind::Ordinary);
            let by_hand = then.moved / then.vix * on.vix[path];
            assert!((on.night[path] - by_hand).abs() < 1e-12);
            let opened = f64::from(on.lines.spot(0)[path]);
            let closed = f64::from(drawn.spot(last)[path]);
            assert!(((opened / closed).ln() - by_hand).abs() < 1e-6, "{path}");
            assert!(on.lines.spot(on.lines.minutes() - 1)[path].is_finite());
            different.push(on.vix[path].to_bits());
        }
        different.sort_unstable();
        different.dedup();
        assert!(different.len() > 3, "{}", different.len());
        assert_eq!(on.lines.minutes(), 375 - OPENS + 1);
    }
}

#[test]
fn a_lent_night_is_brought_to_the_size_of_the_kind_that_borrows_it() {
    let world = a_market(a_hundredth);
    let (known, behind, tomorrow) = on(&world, WHOLE);
    let drawn = paths(&known, &behind, &RULE, DICE).unwrap();
    let nights = nights_before(&behind);
    let mut nights = Nights::of(&nights, NightKind::Ordinary, 0.12, 1).unwrap();
    let around = (&known, &behind, &drawn);
    let mut told = |times: f64| {
        nights.times = times;
        over_night(around, (&tomorrow, &nights), (NightForm::Plain, SEED))
    };
    let [as_it_is, half_as_far_again] = [1.0, 1.5].map(&mut told);
    assert_eq!(as_it_is.taken, half_as_far_again.taken);
    for (one, other) in as_it_is.night.iter().zip(&half_as_far_again.night) {
        assert!((1.5 * one - other).abs() < 1e-12);
    }
}

#[test]
fn a_kept_night_goes_on_with_its_own_next_day() {
    let world = a_market(a_hundredth);
    let (on, nights, _) = drawn(&world, WHOLE, NightForm::Kept);
    for path in 0..20 {
        let next = &world.days[nights.nights[on.taken[path] as usize].next].logs;
        let line: Vec<f64> = (0..on.lines.minutes())
            .map(|at| f64::from(on.lines.spot(at)[path]).ln())
            .collect();
        let moved =
            |of: &[f64], open: usize, [from, to]: [usize; 2]| of[to - open] - of[from - open];
        let times = moved(&line, OPENS, [5, 60]) / moved(next, 0, [5, 60]);
        assert!(times > 0.0);
        for part in [[60, 200], [200, 375]] {
            let ratio = moved(&line, OPENS, part) / moved(next, 0, part);
            assert!(
                (ratio / times - 1.0).abs() < 0.02,
                "{path}: {ratio} for {times}"
            );
        }
    }
}

#[test]
fn where_wide_nights_follow_lively_days_only_the_nights_of_like_days_know_it() {
    let world = a_market_that_turns(0.5, |at, before| {
        let size: f64 = before.windows(2).map(|two| (two[1] - two[0]).powi(2)).sum();
        size.sqrt() * [0.5, -0.5][at / 2 % 2]
    });
    let told = |form: NightForm| {
        let (on, _, drawn) = drawn(&world, LIKE_AN_HOUR, form);
        let size = |path: usize| {
            let line = drawn.spots().path(path);
            let steps = line
                .windows(2)
                .map(|two| f64::from(two[1] / two[0]).ln().powi(2));
            steps.sum::<f64>().sqrt()
        };
        let mut paths: Vec<(f64, f64)> = (0..drawn.count)
            .map(|path| (size(path), on.night[path].abs()))
            .collect();
        paths.sort_by(|a, b| a.0.total_cmp(&b.0));
        let third = paths.len() / 3;
        let mean =
            |of: &[(f64, f64)]| of.iter().map(|(_, night)| night).sum::<f64>() / third as f64;
        mean(&paths[paths.len() - third..]) / mean(&paths[..third])
    };
    let [plain, like] = [NightForm::Plain, NightForm::Like].map(told);
    assert!(like > 1.25 * plain, "{like} and {plain}");
}

#[test]
fn nothing_of_today_s_rest_or_of_tomorrow_is_read() {
    let world = a_market(a_hundredth);
    let mut other = a_market(a_hundredth);
    let rest = other.days[TODAY].logs[FROM + 1..].iter_mut();
    rest.for_each(|log| *log += 0.01);
    other.days[TODAY + 1]
        .logs
        .iter_mut()
        .for_each(|log| *log *= 1.001);
    for night in NightForm::ALL {
        let [one, two] = [&world, &other].map(|world| drawn(world, WHOLE, night).0);
        assert_eq!(one.taken, two.taken);
        assert_eq!(one.night, two.night);
        let last = one.lines.minutes() - 1;
        assert_eq!(one.lines.spot(last), two.lines.spot(last));
    }
}
