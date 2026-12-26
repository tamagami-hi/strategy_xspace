use super::*;
use crate::sweep::seeded::SplitMix64;
use crate::whatif::past::PastMinute;
use time::macros::date;

pub(crate) const OPENS: u16 = 9 * 60 + 15;

pub(crate) fn trading(dates: &[Date]) -> TradingDays {
    let calendar = crate::whatif::days::tests::calendar(dates);
    TradingDays::held(&calendar, crate::exchange::Exchange::Nse, &[])
}

pub(crate) struct Bell(SplitMix64);

impl Bell {
    pub(crate) fn new(seed: u64) -> Self {
        Self(SplitMix64::new(seed))
    }

    pub(crate) fn drawn(&mut self) -> f64 {
        let mut part = || (self.0.next_u64() >> 12) as f64 / (1_u64 << 52) as f64;
        (0..12).map(|_| part()).sum::<f64>() - 6.0
    }
}

pub(crate) const A_MINUTE: f64 = 0.0032;

pub(crate) fn walked(date: Date, vix: f64, bell: &mut Bell, size: impl Fn(&[f64]) -> f64) -> Walk {
    let mut logs = vec![25_000.0_f64.ln()];
    for _ in 0..375 {
        let step = vix / 100.0 * A_MINUTE * size(&logs) * bell.drawn();
        logs.push(logs.last().unwrap() + step);
    }
    let spot: Vec<Option<f64>> = logs.iter().map(|log| Some(log.exp())).collect();
    Walk::of(date, &spot, &vec![Some(vix); 376], Some(vix))
}

fn rows(date: Date, spot: &[Option<i64>], vix: i64) -> Vec<PastMinute> {
    let of = |(at, spot_paise): (usize, &Option<i64>)| PastMinute {
        date,
        minute: OPENS + at as u16,
        expiry: date,
        days_left: 0,
        spot_paise: *spot_paise,
        vix_x100: Some(vix + at as i64),
        smile: None,
        gap: None,
    };
    spot.iter().enumerate().map(of).collect()
}

#[test]
fn a_walk_counts_its_moves_from_the_second_minute_and_bridges_a_missing_one() {
    let spot = [Some(100.0), Some(103.0), Some(104.0), None, Some(102.0)];
    let walk = Walk::of(date!(2021 - 01 - 04), &spot, &[Some(14.0); 5], None);
    let up = (104.0_f64 / 103.0).ln().powi(2);
    let down = (102.0_f64 / 104.0).ln().powi(2);
    assert_eq!((walk.squares(0, 1), walk.last()), (0.0, 4));
    assert!((walk.squares(0, 2) - up).abs() < 1e-15);
    assert!((walk.squares(2, 4) - down).abs() < 1e-15);
    assert!((walk.squares(0, 99) - up - down).abs() < 1e-15);
    assert!(walk.holds(0, 2) && walk.holds(4, 4));
    assert!(!walk.holds(2, 4) && !walk.holds(0, 5));
}

#[test]
fn a_walk_along_begins_at_the_day_s_first_price() {
    let closes = (1..=3).map(|at| (at * MINUTE, 100.0 + at as f64));
    let spot = Minutes::of_closes(closes).opening(Some((0, 99.0)));
    let walk = Walk::along((date!(2022 - 01 - 03), 0, 3 * MINUTE), [&spot, &spot], None);
    let logs: Vec<f64> = walk.logs().iter().map(|log| log.exp()).collect();
    assert_eq!(logs.len(), 4);
    assert!((logs[0] - 99.0).abs() < 1e-9 && (logs[3] - 103.0).abs() < 1e-9);
}

#[test]
fn a_day_without_a_new_level_for_a_quarter_of_an_hour_stood_still() {
    let day = |from: usize, to: usize| {
        let still = from..to;
        let of = |at: usize| Some(100.0 + if still.contains(&at) { from } else { at } as f64);
        let spot: Vec<Option<f64>> = (0..376).map(of).collect();
        Walk::of(date!(2021 - 01 - 04), &spot, &[], None).stood_still()
    };
    assert!(!day(100, 100) && !day(100, 114) && day(100, 115));
    assert!(!day(361, 376) && day(360, 376));
}

#[test]
fn until_half_past_nine_the_evening_s_india_vix_stands() {
    let vix: Vec<Option<f64>> = (0..20).map(|at| Some(20.0 + f64::from(at))).collect();
    let spot = [Some(100.0); 20];
    let walk = Walk::of(date!(2021 - 01 - 04), &spot, &vix, Some(13.0));
    assert_eq!(walk.vix(0), Some(0.13));
    assert_eq!(walk.vix(14), Some(0.13));
    assert_eq!(walk.vix(15), Some(0.35));
    assert_eq!(walk.vix(20), None);
    let without = Walk::of(date!(2021 - 01 - 04), &spot, &vix, None);
    assert_eq!((without.vix(14), without.vix(16)), (None, Some(0.36)));
}

#[test]
fn walks_are_the_table_s_days_before_and_a_week_is_five_trading_days_in_a_row() {
    let dates = crate::whatif::made::weekdays(date!(2021 - 01 - 04), 14);
    let spot = [Some(1_400_000), Some(1_401_000), None, Some(1_399_000)];
    let missing = dates[7];
    let held = dates.iter().filter(|date| **date != missing);
    let table: Vec<PastMinute> = held.flat_map(|date| rows(*date, &spot, 1_450)).collect();
    let table = PastTable::of(&table);
    let last = |date: Date| Some(if date == dates[3] { 2 } else { 3 });
    let walks = Walks::of(&table, dates[13], &trading(&dates), last);
    assert_eq!((walks.days()[2].last(), walks.days()[3].last()), (3, 2));
    let found: Vec<Date> = walks.days().iter().map(|walk| walk.date).collect();
    let before: Vec<Date> = dates[..13]
        .iter()
        .copied()
        .filter(|date| *date != missing)
        .collect();
    assert_eq!(found, before);
    let first = &walks.days()[1];
    assert!((first.logs()[1] - 14_010.0_f64.ln()).abs() < 1e-7);
    assert!(!first.holds(1, 2));
    assert_eq!(first.vix(3).map(|vix| (vix * 1e4).round()), Some(1_453.0));
    assert_eq!(walks.days()[0].vix(3), None);
    assert_eq!(walks.days()[7].vix(3), None);
    let weeks: Vec<bool> = (0..12).map(|at| walks.week_before(at).is_some()).collect();
    let whole = |at: usize| (5..=6).contains(&at) || at == 12;
    assert_eq!(weeks, (0..12).map(whole).collect::<Vec<bool>>());
    assert_eq!(
        walks.week_before(5).map(|week| week[4].date),
        Some(dates[4])
    );
    let before = |at: usize| walks.day_before(at).map(|walk| walk.date);
    let expected = [None, Some(dates[0]), Some(dates[5]), None, Some(dates[8])];
    assert_eq!([0, 1, 6, 7, 8].map(before), expected);
    assert_eq!(walks.last_week().map(|week| week[0].date), Some(dates[8]));
}

#[test]
fn a_hole_counts_on_average_as_the_minutes_it_stands_for() {
    let (mut whole, mut holed) = (0.0, 0.0);
    let mut bell = Bell::new(9);
    for _ in 0..4_000 {
        let mut log = 0.0_f64;
        let spot: Vec<Option<f64>> = (0..=60)
            .map(|_| {
                log += 0.0004 * bell.drawn();
                Some(25_000.0 * log.exp())
            })
            .collect();
        let mut missing = spot.clone();
        missing[20..30].fill(None);
        let day = date!(2026 - 12 - 28);
        let [all, some] = [spot, missing].map(|spot| Walk::of(day, &spot, &[], None));
        assert_eq!(some.squares(0, 29), all.squares(0, 19));
        whole += all.squares(19, 30);
        holed += some.squares(19, 30);
    }
    assert!((holed / whole - 1.0).abs() < 0.06, "{}", holed / whole);
}
