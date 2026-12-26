use super::*;
use crate::whatif::bends::bends_of;
use crate::whatif::bends::tests::{judged, market};
use crate::whatif::made::Market;

fn numbers() -> Numbers {
    Numbers {
        least_days: 4,
        redraws: 50,
        ..Numbers::plan()
    }
}

fn read(market: Market) -> Vec<BendsOfDay> {
    let days = judged(market);
    days.iter().map(|day| bends_of(day, 900, false)).collect()
}

fn of(days: &[BendsOfDay]) -> ByTheMean {
    let found = by_the_mean(days, &numbers());
    assert_eq!((found.len(), found[0].year), (1, 2024));
    found[0].both.clone()
}

#[test]
fn the_mean_gives_a_market_s_number_back_and_nothing_where_the_smile_keeps_its_shape() {
    for truth in [0.0, 0.33, 0.6] {
        let days = read(market(truth, 0.0));
        let found = of(&days);
        let within = 0.04 + 0.1 * truth;
        assert!((found.number - truth).abs() < within, "{found:?}");
        assert_eq!((found.days, found.inside), (12, true));
        let [low, high] = found.range.unwrap();
        assert!(low <= found.number && found.number <= high);
        let apart = &by_the_mean(&days, &numbers())[0].by_days_left;
        let lefts: Vec<(usize, usize)> = apart
            .iter()
            .map(|(left, made)| (*left, made.days))
            .collect();
        assert_eq!(lefts, [(0, 6), (1, 6)]);
    }
}

#[test]
fn volatility_that_jumps_about_moves_the_mean_s_number_no_further_than_its_range() {
    let found = of(&read(market(0.33, 0.15)));
    let [low, high] = found.range.unwrap();
    assert!(low <= 0.33 && 0.33 <= high, "{found:?}");
}

#[test]
fn a_year_s_own_days_enter_nothing_and_every_day_before_counts_once() {
    let days = read(market(0.33, 0.0));
    let other = read(market(0.0, 0.0));
    let in_year = |days: &[BendsOfDay], year: i32| -> Vec<BendsOfDay> {
        let moved = |day: &BendsOfDay| {
            let mut moved = day.clone();
            moved.date = day.date.replace_year(year).unwrap();
            moved
        };
        days.iter().map(moved).collect()
    };
    let both = [in_year(&days, 2021), in_year(&other, 2022)].concat();
    let found = by_the_mean(&both, &numbers());
    let named: Vec<i32> = found.iter().map(|held| held.year).collect();
    assert_eq!(named, [2022, 2023]);
    assert_eq!(found[0].both.number, of(&days).number);
    let mixed = found[1].both.clone();
    assert_eq!(mixed.days, 24);
    assert!(0.08 < mixed.number && mixed.number < 0.25, "{mixed:?}");
    let mut longer = both.clone();
    let gaps = &mut longer[0].gaps;
    gaps.pairs *= 3;
    gaps.sums.iter_mut().for_each(|sum| *sum *= 3.0);
    let twice = by_the_mean(&longer, &numbers());
    assert_eq!(twice[1].both.number, mixed.number);
}

#[test]
fn a_later_smile_without_a_bend_is_counted_and_too_few_days_make_no_number() {
    let days = read(market(0.33, 0.0));
    assert_eq!(by_the_mean(&days[..3], &numbers()), []);
    let then = first_smile();
    let mut now = then.clone();
    now.points.retain(|point| point.x.abs() < 0.9 * now.height);
    let mut gaps = Gaps::default();
    assert_eq!(gaps.add(&then, &now), Err(NO_BEND_LATER));
    assert_eq!(gaps, Gaps::default());
}

fn first_smile() -> Cut {
    let held = judged(market(0.33, 0.0));
    held[0].cut(held[0].starts(900).next().unwrap()).unwrap()
}

#[test]
fn both_smiles_are_read_through_the_strikes_that_both_of_them_reach() {
    let whole = first_smile();
    let (mut then, mut now) = (whole.clone(), whole.clone());
    let heights = |point: &Point| point.x.abs() / whole.height;
    then.points.retain(|point| heights(point) < 1.15);
    now.points
        .retain(|point| !(0.95..1.2).contains(&heights(point)));
    let mut gaps = Gaps::default();
    assert_eq!(gaps.add(&then, &now), Err(NO_BEND_LATER));
    assert_eq!(gaps.add(&whole, &now), Ok(()));
    let nothing = gaps.sums[tried(false).partition_point(|number| *number < -1e-9)];
    assert!(
        nothing.abs() < 1e-9,
        "one smile, the same strikes: {nothing}"
    );
}

#[test]
fn a_smile_that_ends_just_past_its_height_is_drawn_on_and_leaves_no_pair_out() {
    let whole = first_smile();
    let mut short = whole.clone();
    short
        .points
        .retain(|point| point.x.abs() < 1.15 * whole.height);
    let mut later = whole.clone();
    later.moment.tau /= 2.5;
    let of = |then: &Cut| {
        let mut gaps = Gaps::default();
        gaps.add(then, &later).unwrap();
        gaps.of_the_day().unwrap()
    };
    let (short, whole) = (of(&short), of(&whole));
    assert!(short.iter().zip(&whole).all(|(short, whole)| {
        short == whole || (short - whole).abs() < 0.02 * whole.abs().max(0.1)
    }));
    assert!(short[0].is_finite());
}

#[test]
fn a_number_lies_where_the_sums_cross_nothing_and_an_end_of_the_search_is_named() {
    let from = |lowest: f64| -> Vec<f64> {
        tried(false)
            .into_iter()
            .map(|number| number - lowest)
            .collect()
    };
    assert_eq!(where_nothing_is_missed(&from(0.33)), (0.33, true));
    assert_eq!(where_nothing_is_missed(&from(-2.0)), (-1.0, false));
    assert_eq!(where_nothing_is_missed(&from(3.0)), (2.0, false));
    let mut unsaid = from(0.33);
    unsaid[27..].fill(f64::INFINITY);
    assert_eq!(where_nothing_is_missed(&unsaid), (0.3, false));
}
