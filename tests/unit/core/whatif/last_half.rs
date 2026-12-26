use super::*;
use crate::whatif::behind::Form;
use crate::whatif::behind::tests::{MadeDay, REMEMBERS, RULE, VIX, World, left, made_day, others};
use crate::whatif::dice::day_of;
use crate::whatif::made::weekdays;
use crate::whatif::paths::{Dice, Paths, paths};
use crate::whatif::price::tests::Play;
use crate::whatif::price::{Contract, Pricer};
use crate::whatif::vix_along::vix_along;
use crate::whatif::walk::tests::Bell;
use time::Date;
use time::macros::date;

const THREE: usize = 345;
const CLOSE: usize = 375;
const MONTHLY: [Date; 6] = [
    date!(2022 - 01 - 27),
    date!(2022 - 02 - 24),
    date!(2022 - 03 - 31),
    date!(2022 - 04 - 28),
    date!(2022 - 05 - 26),
    date!(2022 - 06 - 30),
];
const PLAIN: Form = Form {
    run: 60,
    remembers: false,
    one_size: false,
};

fn stretched(mut day: MadeDay, times: f64) -> MadeDay {
    let steps: Vec<f64> = day.logs.windows(2).map(|two| two[1] - two[0]).collect();
    for at in THREE + 1..=CLOSE {
        day.logs[at] = day.logs[at - 1] + times * steps[at - 1];
    }
    day
}

pub(crate) struct Month {
    pub world: World,
    pub today: MadeDay,
    weekly: MadeDay,
}

pub(crate) fn month(times: f64) -> Month {
    let dates = weekdays(date!(2022 - 01 - 03), 160);
    let mut bell = Bell::new(5);
    let mut days = others(&dates[..150], &mut bell);
    for (at, day) in days.iter_mut().enumerate() {
        if at % 5 == 3 {
            *day = made_day(left(dates[at], dates[at], 0), &mut bell, (1.1, 0.0, 0.1));
        }
        day.climbs = (at % 7) as f64 / 10.0 - 0.3;
    }
    let days = days.into_iter().map(|day| {
        let monthly = MONTHLY.contains(&day.day.date);
        stretched(day, if monthly { times } else { 1.0 })
    });
    let days: Vec<MadeDay> = days.collect();
    let expiry = |at: usize, bell: &mut Bell| {
        let day = left(dates[at], dates[at], 0);
        made_day(day, bell, (0.8, 0.0, 0.0))
    };
    let (today, weekly) = (expiry(148, &mut bell), expiry(143, &mut bell));
    assert_eq!(today.day.date, date!(2022 - 07 - 28));
    Month {
        world: World::of(&dates, days),
        today,
        weekly,
    }
}

impl Month {
    pub(crate) fn into_play(self) -> Play {
        Play {
            world: self.world,
            today: self.today,
        }
    }

    fn paths(&self, today: &MadeDay, (at, form): (usize, Form)) -> (Behind, Paths) {
        let behind = self.world.behind(today.day, form);
        let dice = Dice {
            seed: 3,
            paths: 120,
            least_past_days: 1,
        };
        let drawn = paths(&self.world.known(today, at), &behind, &RULE, dice).unwrap();
        (behind, drawn)
    }

    fn came(&self, behind: &Behind) -> Vec<(Date, f64)> {
        let before = self.world.days.iter();
        let before = before.filter(|day| day.day.date < behind.day().date);
        let came = before.map(|day| {
            let size = of_the_half(&day.logs[THREE..]) / behind.usual(1.0, (THREE, CLOSE));
            let said = behind.size(&day.logs[..=THREE], THREE, vix_at(day, THREE));
            (day.day.date, size / said)
        });
        came.collect()
    }
}

fn vix_at(day: &MadeDay, at: usize) -> f64 {
    let vix = VIX * (day.climbs * at as f64 / 375.0).exp();
    (vix * 100.0).round() / 10_000.0
}

fn of_the_half(logs: &[f64]) -> f64 {
    let squares = logs.windows(2).map(|two| (two[1] - two[0]).powi(2));
    squares.sum::<f64>().sqrt()
}

fn mean(of: impl Iterator<Item = f64> + Clone) -> f64 {
    of.clone().sum::<f64>() / of.count() as f64
}

#[test]
fn few_monthly_days_pull_the_size_toward_every_day_s_and_many_leave_it() {
    assert_eq!(livelier(f64::NAN, 0), 1.0);
    assert_eq!(livelier(2.0, 30), 2.0_f64.sqrt());
    assert_eq!(livelier(1.0, 7), 1.0);
    let sizes = [0, 1, 10, 100, 10_000].map(|days| livelier(2.0, days));
    assert!(
        sizes.windows(2).all(|two| two[0] < two[1]) && 2.0 - sizes[4] < 0.01,
        "{sizes:?}"
    );
}

#[test]
fn the_size_is_that_of_monthly_days_over_every_day_s_from_the_days_before_alone() {
    let mut month = month(2.0);
    let behind = month.world.behind(month.today.day, REMEMBERS);
    let half = behind.last_half.as_ref().unwrap();
    let came = month.came(&behind);
    let monthly = came.iter().filter(|(date, _)| MONTHLY.contains(date));
    let times = mean(monthly.map(|(_, came)| *came)) / mean(came.iter().map(|(_, came)| *came));
    let by_hand = times.powf(6.0 / 36.0);
    assert!(times > 1.5, "{times}");
    assert_eq!((half.from, half.monthly_days), (THREE, 6));
    assert!((half.livelier / by_hand - 1.0).abs() < 1e-3);
    let after = month.world.days.last_mut().unwrap();
    assert!(after.day.date < month.today.day.date);
    let later = stretched(month.today.clone(), 9.0);
    month.world.days.push(later);
    let again = month.world.behind(month.today.day, REMEMBERS);
    assert_eq!(again.last_half, behind.last_half);
}

#[test]
fn only_a_monthly_expiry_day_has_a_last_half_hour_of_its_own() {
    let month = month(2.0);
    let of = |runs: Vec<Run>| -> Vec<(usize, usize)> {
        runs.iter().map(|run| (run.from, run.to)).collect()
    };
    for form in [PLAIN, REMEMBERS] {
        let behind = month.world.behind(month.today.day, form);
        assert_eq!(of(behind.runs(320)), [(320, THREE), (THREE, CLOSE)]);
        assert_eq!(of(behind.runs(THREE)), [(THREE, CLOSE)]);
        assert_eq!(of(behind.runs(361)), [(361, CLOSE)]);
        let first = behind.runs(30)[0];
        assert!(std::ptr::eq(behind.lenders(first), behind.alike()));
        assert_eq!((behind.livelier(first), behind.dice_of(first)), (1.0, 0));
        let last = behind.runs(30).pop().unwrap();
        assert_eq!(behind.lenders(last).len(), 147);
        assert!(behind.dice_of(last) > CLOSE);
        let weekly = month.world.behind(month.weekly.day, form);
        let dates = weekdays(date!(2022 - 01 - 03), 160);
        let before = month.world.behind(left(dates[147], dates[148], 1), form);
        for other in [&weekly, &before] {
            assert_eq!(other.last_half, None);
            let cut = other.runs(30);
            assert_eq!(cut, runs(30, CLOSE, form.run));
            let last = *cut.last().unwrap();
            assert!(std::ptr::eq(other.lenders(last), other.alike()));
            assert_eq!(other.livelier(last), 1.0);
            assert_eq!(other.dice_of(last), last.from / form.run);
        }
    }
}

#[test]
fn the_last_half_hour_is_drawn_from_every_past_day_at_the_monthly_size() {
    let month = month(2.0);
    for form in [
        PLAIN,
        REMEMBERS,
        Form {
            one_size: true,
            ..PLAIN
        },
    ] {
        let (behind, paths) = month.paths(&month.today, (THREE, form));
        let livelier = behind.last_half.as_ref().unwrap().livelier;
        let said = behind.size(&month.today.logs[..=THREE], THREE, VIX / 100.0);
        let came = month.came(&behind);
        let [run] = &paths.runs[..] else {
            panic!("{} runs", paths.runs.len());
        };
        let mut others = 0;
        for path in 0..paths.count {
            let levels = paths.spots().path(path);
            let logs: Vec<f64> = levels.iter().map(|level| f64::from(*level).ln()).collect();
            let size = of_the_half(&logs) / behind.usual(1.0, (THREE, CLOSE));
            let (date, came) = came[run.taken[path] as usize];
            assert!((size / (said * came * livelier) - 1.0).abs() < 0.02);
            others += usize::from(
                month
                    .world
                    .days
                    .iter()
                    .any(|day| day.day.date == date && day.day.days_left > 0),
            );
        }
        assert!(others > paths.count / 2, "{others}");
    }
}

#[test]
fn volatility_goes_on_as_it_stood_and_options_are_priced_to_the_settlement() {
    let month = month(1.0);
    let (behind, paths) = month.paths(&month.today, (320, REMEMBERS));
    let [first, last] = &paths.runs[..] else {
        panic!("{} runs", paths.runs.len());
    };
    assert_ne!(first.taken, last.taken);
    let along = vix_along(&paths, &behind, CLOSE - 320);
    for path in [0, 50, 119] {
        let each = [(first, 320, THREE), (last, THREE, CLOSE)].map(|(run, from, to)| {
            let lender = &behind.lenders(run.run)[run.taken[path] as usize];
            let walk = behind.walk(lender);
            (walk.vix(to).unwrap() / walk.vix(from).unwrap()).ln()
        });
        let found = f64::from(along[path]);
        assert!((found - each.iter().sum::<f64>()).abs() < 1e-6);
        let lender = &behind.lenders(last.run)[last.taken[path] as usize];
        let lent = behind.lent(lender, last.run, THREE, &RULE).unwrap();
        assert!(lent.own.iter().all(|own| *own == 1.0));
        let small = paths.small(path, CLOSE - 320);
        assert!(small.iter().all(|small| small.is_finite()));
    }
    let known = month.world.known(&month.today, 320);
    let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
    let strike = known.prices().strikes[known.prices().strikes.len() / 2];
    let side = crate::archive::chain::columns::Side::Call;
    let priced = pricer.contract(Contract { side, strike });
    assert!(priced.values.iter().all(|price| price.is_finite()));
    let weights = crate::whatif::dice::Weights::of(&[1.0; 50]).unwrap();
    let drawn = |run: Run| day_of(3, 7, behind.dice_of(run), &weights);
    assert_eq!(drawn(last.run), day_of(3, 7, ITS_OWN_DICE, &weights));
}
