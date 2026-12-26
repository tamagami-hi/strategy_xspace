use super::tests::{auctioned, clock, three};
use super::*;
use crate::whatif::spot::Minutes;
use crate::whatif::spot::tests::sessions;
use time::macros::date;

const MINUTES: [f64; 5] = [8.0, 3.0, 2.0, 2.0, 1.0];
const SHARES: [f64; 5] = [0.5, 0.1875, 0.125, 0.125, 0.0625];
const EXPIRY: Date = date!(2023 - 03 - 02);

fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-12, "{found} for {expected}");
}

fn opening(rows: Vec<PastDay>) -> Vec<PastDay> {
    let of = |row: PastDay| PastDay {
        averaging_opens: MINUTES.map(|square| Some(row.vix * square.sqrt())).into(),
        ..row
    };
    rows.into_iter().map(of).collect()
}

fn slot_of(clock: &Clock, date: Date) -> Vec<f64> {
    let opens = unix_second(date, time!(15:00));
    let slot = clock.between(opens, opens + SLOT);
    let minutes = (opens..opens + SLOT).step_by(MINUTE as usize);
    minutes
        .map(|from| clock.between(from, from + MINUTE) / slot)
        .collect()
}

#[test]
fn the_five_minutes_with_which_the_averaging_opens_have_shares_of_their_own_in_their_slot() {
    let before = date!(2023 - 03 - 01);
    let mut rows = three();
    rows.iter_mut()
        .for_each(|row| row.date -= time::Duration::days(1));
    let own = clock(opening(rows.clone()), &[before, EXPIRY]).unwrap();
    for date in [before, EXPIRY] {
        for (found, share) in slot_of(&own, date).into_iter().zip(SHARES) {
            near(found, share);
        }
    }
    let even = clock(rows, &[before, EXPIRY]).unwrap();
    for date in [before, EXPIRY] {
        let at = |time| unix_second(date, time);
        for (from, to) in [
            (time!(9:15), time!(15:30)),
            (time!(15:00), time!(15:05)),
            (time!(14:55), time!(15:00)),
            (time!(15:05), time!(15:06)),
        ] {
            let of = |clock: &Clock| clock.between(at(from), at(to));
            near(of(&own), of(&even));
        }
    }
}

#[test]
fn a_heavy_first_minute_counts_nearly_whole_in_the_mean_and_is_gone_a_minute_later() {
    let (own, even) = (
        clock(opening(three()), &[EXPIRY]).unwrap(),
        clock(three(), &[EXPIRY]).unwrap(),
    );
    let at = |clock: &Clock, time| clock.left(unix_second(EXPIRY, time));
    let slot = even.between(
        unix_second(EXPIRY, time!(15:00)),
        unix_second(EXPIRY, time!(15:05)),
    );
    let whole = |minute: f64| ((30.0 - minute).powi(3) - (29.0 - minute).powi(3)) / 3.0;
    let minutes = |from: usize, of: &dyn Fn(usize) -> f64| -> f64 {
        (from..5)
            .map(|minute| of(minute) * whole(minute as f64))
            .sum()
    };
    for from in 0..5 {
        let now = unix_second(EXPIRY, time!(15:00)) + from as u64 * MINUTE;
        let square = (30.0 - from as f64).powi(2);
        let gained = minutes(from, &|minute| SHARES[minute]) - minutes(from, &|_| 0.2);
        near(own.left(now) - even.left(now), slot * gained / square);
    }
    assert!(at(&own, time!(14:59)) > at(&even, time!(14:59)));
    assert!(at(&own, time!(15:01)) < at(&even, time!(15:01)));
    near(at(&own, time!(15:05)), at(&even, time!(15:05)));
}

#[test]
fn a_day_that_settles_without_a_mean_keeps_its_slot_even() {
    let days = [date!(2026 - 07 - 31), date!(2026 - 08 - 03)];
    let past = opening(auctioned([Some(0.01), Some(0.01), None]));
    let clock = clock(past, &days).unwrap();
    for (found, share) in slot_of(&clock, days[0]).into_iter().zip(SHARES) {
        near(found, share);
    }
    for found in slot_of(&clock, days[1]) {
        near(found, 0.2);
    }
}

#[test]
fn a_minute_no_day_knows_leaves_the_slot_even_and_one_that_a_day_lacks_is_the_others_mean() {
    let mut rows = opening(three());
    rows[1].averaging_opens[0] = None;
    let some = clock(rows.clone(), &[EXPIRY]).unwrap();
    for (found, share) in slot_of(&some, EXPIRY).into_iter().zip(SHARES) {
        near(found, share);
    }
    for row in &mut rows {
        row.averaging_opens[3] = None;
    }
    let none = clock(rows, &[EXPIRY]).unwrap();
    for found in slot_of(&none, EXPIRY) {
        near(found, 0.2);
    }
}

#[test]
fn a_past_day_keeps_the_moves_of_those_minutes_only_where_the_settlement_is_a_mean() {
    let of = |date: Date| {
        let hours = Hours::of(&sessions(), Index::Nifty, date).unwrap();
        let price = |minute: u64| 100.0 + (minute * minute) as f64 / 1_000.0;
        let held = (1..=375).filter(|minute| *minute != 348);
        let minutes = held.map(|minute| (hours.open + minute * MINUTE, price(minute)));
        let minutes = Minutes::made([(hours.open, 100.0)], minutes);
        let moved = |from: u64| Some((price(from + 1) / price(from)).ln());
        let day = PastDay::of(date, hours, &minutes, 12.0, None);
        (
            day.averaging_opens,
            [moved(345), moved(346), None, None, moved(349)],
        )
    };
    let (kept, expected) = of(EXPIRY);
    assert_eq!(kept, expected);
    let (auction, _) = of(date!(2026 - 08 - 04));
    assert_eq!(auction, []);
}
