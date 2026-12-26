use super::*;
use crate::archive::chain::columns::Side;
use crate::whatif::behind::tests::{Played, REMEMBERS, RULE};
use crate::whatif::cut::Prices;
use crate::whatif::paths::{Dice, Paths, paths};
use crate::whatif::played::Closes;
use crate::whatif::price::tests::{Play, play};
use time::Date;

const DICE: Dice = Dice {
    seed: 8,
    paths: 7,
    least_past_days: 1,
};

fn of(side: Side, strike: f64) -> Contract {
    Contract { side, strike }
}

pub(super) fn both(strike: f64) -> [Contract; 2] {
    [of(Side::Call, strike), of(Side::Put, strike)]
}

fn on_paths(days_left: usize, from: usize, test: impl Fn(&Pricer<'_>, &Paths)) {
    let Play { world, today } = play(days_left);
    let (known, behind) = (
        world.known(&today, from),
        world.behind(today.day, REMEMBERS),
    );
    let paths = paths(&known, &behind, &RULE, DICE).unwrap();
    test(
        &Pricer::new(&known, &behind, &paths, &RULE).unwrap(),
        &paths,
    );
}

pub(super) fn summed(told: &Shares) -> f64 {
    told.index + told.time + told.volatility + told.smile + told.futures_gap
}

#[test]
fn along_a_line_the_parts_are_the_price_s_change_at_every_minute() {
    for (days_left, from) in [(1, 60), (0, 300)] {
        on_paths(days_left, from, |pricer, paths| {
            let last = paths.minutes() - 1;
            let straddle = both(25_050.0);
            for legs in [&straddle[..1], &straddle[1..], &straddle] {
                let told = along(pricer, legs, (3, last));
                let start = told[0].unwrap().1;
                for (minute, told) in told.iter().enumerate() {
                    let (told, price) = told.unwrap();
                    let off = summed(&told) - (price - start);
                    assert!(off.abs() < 0.01, "{days_left} {minute}: {off}");
                }
                let parts = on_a_line(pricer, legs, (3, last));
                for (told, parts) in told.iter().zip(parts) {
                    let ((told, price), parts) = (told.unwrap(), parts.unwrap());
                    let changed = shown_paise(price) - shown_paise(start);
                    assert_eq!((parts.changed, parts.told()), (Some(changed), changed));
                    let rounded = parts.volatility.unwrap() - paise(told.volatility);
                    assert!(rounded.abs() <= 10, "{rounded}");
                    assert_eq!((parts.time, parts.left_over), (paise(told.time), Some(0)));
                }
            }
        });
    }
}

#[test]
fn for_a_bought_option_gamma_never_falls_and_time_never_rises() {
    for (days_left, from) in [(1, 60), (0, 300)] {
        on_paths(days_left, from, |pricer, paths| {
            for contract in both(25_000.0) {
                let told = along(pricer, &[contract], (5, paths.minutes() - 1));
                let told: Vec<Shares> = told.into_iter().map(|told| told.unwrap().0).collect();
                for two in told.windows(2) {
                    assert!(two[1].gamma >= two[0].gamma - 1e-6);
                    assert!(two[1].time <= two[0].time + 1e-3);
                }
                let end = told[told.len() - 1];
                assert!(end.gamma > 1.0 && end.time < -1.0, "{end:?}");
            }
        });
    }
}

#[test]
fn what_is_said_of_a_minute_stands_whatever_comes_after() {
    on_paths(1, 60, |pricer, _| {
        let legs = both(24_950.0);
        let whole = on_a_line(pricer, &legs, (2, 300));
        assert_eq!(on_a_line(pricer, &legs, (2, 120))[..], whole[..=120]);
    });
}

#[test]
fn after_a_halt_and_without_a_volatility_nothing_is_said() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let mut columns = [known.moment().index as f32, 0.008, 1.0].map(|value| vec![value; 316]);
    columns[1][30] = -0.02;
    columns[0][40..].fill(f32::NAN);
    let told = |columns: [Vec<f32>; 3]| {
        let paths = Paths::of(60, 1, columns);
        let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
        let told = on_a_line(&pricer, &both(25_000.0), (0, 60));
        told.iter().map(Option::is_some).collect::<Vec<bool>>()
    };
    let expected = |minute: usize| minute != 30 && minute < 40;
    assert_eq!(
        told(columns.clone()),
        (0..=60).map(expected).collect::<Vec<bool>>()
    );
    columns[1][0] = -0.02;
    assert!(told(columns).iter().all(|told| !told));
}

struct Untraded<'a> {
    day: Played<'a>,
    at: u64,
    strike: f64,
}

impl PlayedDay for Untraded<'_> {
    fn date(&self) -> Date {
        self.day.date()
    }

    fn expiry(&self) -> Option<Date> {
        self.day.expiry()
    }

    fn opened(&self, open: u64) -> Option<f64> {
        self.day.opened(open)
    }

    fn closes(&self, ends: u64) -> Closes {
        self.day.closes(ends)
    }

    fn traded(&self, open: u64, ends: u64) -> Option<Prices> {
        let mut prices = self.day.traded(open, ends)?;
        let at = prices
            .strikes
            .iter()
            .position(|strike| *strike == self.strike);
        if let Some(at) = at.filter(|_| ends == self.at) {
            (prices.calls[at], prices.puts[at]) = (None, None);
        }
        Some(prices)
    }
}

fn real(days_left: usize, (from, to): (usize, usize), untraded: usize) -> Vec<Option<Parts>> {
    let Play { world, mut today } = play(days_left);
    for (at, height) in today.heights.iter_mut().enumerate() {
        *height *= 1.0 + 0.0005 * at as f64;
    }
    for log in &mut today.logs[to + 1..] {
        *log += 0.01;
    }
    let timed = world.timed(today.day);
    let day = Untraded {
        at: timed.hours.open + untraded as u64 * MINUTE,
        strike: 25_000.0,
        day: Played {
            made: &today,
            timed: &timed,
        },
    };
    let behind = world.behind(today.day, REMEMBERS);
    let (known, later) = (world.known(&today, from), world.known(&today, to));
    on_the_day(&day, (&known, &later), &behind, &both(25_000.0))
}

#[test]
fn on_the_real_day_the_parts_and_what_is_left_over_are_the_real_change() {
    let told = real(1, (60, 260), 150);
    assert_eq!(told.len(), 201);
    for (minute, parts) in told.iter().enumerate() {
        let parts = parts.unwrap();
        let known = minute != 90;
        assert_eq!(
            (parts.changed.is_some(), parts.left_over.is_some()),
            (known, known)
        );
        if let (Some(changed), Some(left_over)) = (parts.changed, parts.left_over) {
            assert_eq!(parts.told() + left_over, changed);
            assert!(left_over.abs() < 60, "{minute}: {left_over}");
        }
    }
    let end = told[200].unwrap();
    assert!(end.time < -100 && end.volatility.unwrap() > 100, "{end:?}");
    assert_eq!(real(1, (60, 160), 150)[..], told[..=100]);
}

#[test]
fn after_three_o_clock_of_an_expiry_day_time_and_volatility_are_one() {
    let told = real(0, (300, 365), 352);
    let at_three = told[45].unwrap();
    assert!(at_three.volatility.is_some());
    for (minute, parts) in told.iter().enumerate().skip(46) {
        assert_eq!(parts.is_some(), minute != 52);
        if let Some(parts) = parts {
            assert_eq!((parts.volatility, parts.smile), (None, None));
            assert_eq!(parts.left_over, at_three.left_over);
            let left_over = parts.left_over.unwrap();
            assert_eq!(Some(parts.told() + left_over), parts.changed);
        }
    }
}
