use super::*;
use crate::whatif::decay::NEAR;
use crate::whatif::growth::Growth;
use crate::whatif::made::{Held, Market, Truth};
use crate::whatif::nights::{evening, morning};
use crate::whatif::threads::spread;
use crate::whatif::usual::{NearDay, usual};
use time::macros::date;

const TRUTH: Truth = Truth::Height {
    fall: 1.0,
    rise: 1.0,
};

pub(crate) fn market(bends: f64, noise: f64) -> Market {
    let dates = crate::whatif::made::weekdays(date!(2023 - 06 - 05), 12);
    Market {
        bend: 14.0,
        noise,
        bends,
        ..Market::of(TRUTH, dates)
    }
}

pub(crate) fn judged(market: Market) -> Vec<Judged> {
    let held = Held::of(market);
    spread(4, &held.market.days(), |day| {
        Judged::read(*day, &held.market.frames(day), &held.known()).unwrap()
    })
}

pub(crate) fn grows_as(days: &[Judged], times: f64) -> [Growth; NEAR.len()] {
    let read: Vec<BendsOfDay> = days.iter().map(|day| bends_of(day, 900, false)).collect();
    let smiles: Vec<NearDay<'_>> = read
        .iter()
        .map(|day| (day.days_left, &day.smiles))
        .collect();
    usual(&smiles, 1, 0).unwrap().growth.map(|usual| Growth {
        gain: usual.gain.map(|gain| times * gain),
        ..usual
    })
}

fn best(days: &[BendsOfDay], slice: Slice) -> f64 {
    let mut sums = vec![0.0; tried(false).len()];
    for errors in days.iter().filter_map(|day| day.errors(slice)) {
        for (sum, error) in sums.iter_mut().zip(errors) {
            *sum += f64::from(error);
        }
    }
    let least = (0..sums.len()).min_by(|a, b| sums[*a].total_cmp(&sums[*b]));
    tried(false)[least.unwrap()]
}

#[test]
fn the_numbers_tried_go_from_minus_1_to_2_by_a_twentieth_and_hold_0() {
    let tried = tried(false);
    assert_eq!((tried.len(), tried[0], tried[60]), (61, -1.0, 2.0));
    assert_eq!(tried[20], 0.0);
}

#[test]
fn a_market_whose_smile_bends_by_a_number_gives_that_number_back_in_every_slice() {
    for truth in [0.0, 0.5] {
        let days: Vec<BendsOfDay> = judged(market(truth, 0.0))
            .iter()
            .map(|day| bends_of(day, 900, false))
            .collect();
        for slice in Slice::ALL
            .into_iter()
            .filter(|slice| *slice != Slice::Night)
        {
            let found = best(&days, slice);
            assert!((found - truth).abs() < 0.11, "{}: {found}", slice.name());
        }
    }
}

#[test]
fn volatility_that_jumps_about_as_a_whole_does_not_move_the_number() {
    let days: Vec<BendsOfDay> = judged(market(0.0, 0.15))
        .iter()
        .map(|day| bends_of(day, 900, false))
        .collect();
    let found = best(&days, Slice::Every);
    assert!(found.abs() < 0.11, "{found}");
}

#[test]
fn a_pair_never_ends_in_the_settlement_s_last_half_hour_or_on_another_day() {
    let days = judged(market(0.0, 0.0));
    let expiry = days.iter().find(|day| day.day.days_left == 0).unwrap();
    let found = bends_of(expiry, 900, false);
    let pairs = |slice| {
        let at = Slice::ALL.iter().position(|held| *held == slice).unwrap();
        found.sums[at].pairs
    };
    let starts: Vec<u64> = expiry.starts(900).collect();
    let within = |after: After| {
        let ends = starts
            .iter()
            .map(|start| after.end(*start, expiry.hours.close));
        let settles = expiry.clock().settles();
        ends.flatten().filter(|end| end + 1800 < settles).count() as u32
    };
    let lengths = LENGTHS.map(|after| pairs(Slice::Length(after)));
    assert_eq!(lengths, LENGTHS.map(within));
    assert_eq!(pairs(Slice::Every), lengths[0] + lengths[1]);
    let parts = [0, 1, 2].map(|part| pairs(Slice::From(part)));
    assert!(parts.iter().all(|pairs| *pairs > 0));
    assert_eq!(parts.iter().sum::<u32>(), pairs(Slice::Every));
    assert_eq!(pairs(Slice::DaysLeft(0)), pairs(Slice::Every));
    assert_eq!((pairs(Slice::DaysLeft(1)), pairs(Slice::Night)), (0, 0));
    assert_eq!(found.missed, Missed::new());
}

#[test]
fn the_night_is_read_from_the_close_to_the_next_morning_and_stands_in_no_other_slice() {
    let still = Market {
        truth: Truth::Moves,
        ..market(0.0, 0.0)
    };
    let days = judged(still);
    let last = days.iter().position(|day| day.day.days_left == 1).unwrap();
    let (evening, morning) = (
        evening(&days[last]).unwrap(),
        morning(&days[last + 1]).unwrap(),
    );
    let found = over_the_night(&evening, &morning, false);
    let held: Vec<Slice> = Slice::ALL
        .into_iter()
        .filter(|slice| found.errors(*slice).is_some())
        .collect();
    assert_eq!(held, [Slice::Night]);
    assert_eq!((found.date, found.days_left), (days[last].day.date, 1));
    let least = best(&[found], Slice::Night);
    assert!(least.abs() < 0.11, "{least}");
}

#[test]
fn without_a_bend_at_the_start_a_pair_is_counted_and_not_read() {
    let mut narrow = market(0.0, 0.0);
    narrow.strikes_a_side = 3;
    let found = bends_of(&judged(narrow)[0], 900, false);
    assert_eq!(found.errors(Slice::Every), None);
    assert!(found.missed[NO_BEND] > 0, "{:?}", found.missed);
}

#[test]
fn the_noise_of_single_strikes_is_read_and_moves_only_the_number_that_does_not_allow_for_it() {
    let found = |strike_noise: f64| {
        let market = Market {
            strike_noise,
            ..market(0.5, 0.0)
        };
        let days: Vec<BendsOfDay> = judged(market)
            .iter()
            .map(|day| bends_of(day, 900, false))
            .collect();
        let mut scatters: Vec<f64> = days.iter().filter_map(|day| day.scatter).collect();
        scatters.sort_by(f64::total_cmp);
        let of = |slice| best(&days, slice);
        (
            scatters[scatters.len() / 2],
            of(Slice::Every),
            of(Slice::NoiseAllowed),
        )
    };
    let (smooth, every, allowed) = found(0.0);
    assert!(smooth < 0.004, "ticks alone: {smooth}");
    assert!((every - 0.5).abs() < 0.11 && (allowed - 0.5).abs() < 0.16);
    let (noisy, _, _) = found(0.03);
    assert!((noisy - 0.033).abs() < 0.006, "{noisy}");
    let (_, pulled, allowed) = found(0.08);
    assert!(pulled < 0.31, "{pulled} {allowed}");
    assert!((allowed - 0.5).abs() < 0.16, "{allowed}");
}

#[test]
fn the_finer_steps_hold_every_coarse_one_to_the_bit_and_four_between_each_two() {
    let (coarse, finer) = (tried(false), tried(true));
    assert_eq!((coarse.len(), finer.len()), (61, 301));
    assert_eq!((coarse[0], coarse[60]), (-1.0, 2.0));
    let every_fifth: Vec<f64> = finer.iter().copied().step_by(5).collect();
    assert_eq!(coarse, every_fifth);
    assert_eq!((coarse[25], finer[143]), (0.25, 0.43));
}
