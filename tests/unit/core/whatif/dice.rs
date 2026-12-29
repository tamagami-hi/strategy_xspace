use super::*;
use crate::whatif::alike::weight;
use crate::whatif::threads::spread;

const SEED: u64 = 2_026;

fn drawn(weights: &[f64], paths: u32, run: usize) -> Vec<usize> {
    let weights = Weights::of(weights).unwrap();
    let paths = 0..paths;
    paths
        .map(|path| day_of(SEED, path, run, &weights))
        .collect()
}

fn levels(days: usize) -> Vec<f64> {
    let mut dice = SplitMix64::new(7);
    let of = |_| 14.0 * (0.9 * (share(&mut dice) + share(&mut dice) - 1.0)).exp();
    (0..days).map(of).collect()
}

fn alike(levels: &[f64], now: f64) -> Vec<f64> {
    levels.iter().map(|then| weight(now, *then)).collect()
}

#[test]
fn days_are_drawn_as_often_as_they_weigh_whatever_the_size_of_the_weights() {
    let weights = [0.0, 0.02, 0.6, 0.01, 0.3, 0.07];
    let total: f64 = weights.iter().sum();
    let small = weights.map(|weight| weight / 1_000.0);
    let days = drawn(&weights, 200_000, 3);
    assert_eq!(days, drawn(&small, 200_000, 3));
    for (day, weight) in weights.iter().enumerate() {
        let share = days.iter().filter(|held| **held == day).count() as f64 / 200_000.0;
        let expected = weight / total;
        let error = (expected * (1.0 - expected) / 200_000.0).sqrt();
        assert!((share - expected).abs() <= 4.0 * error, "{day}: {share}");
    }
}

#[test]
fn the_same_path_and_run_take_the_same_day_on_any_thread() {
    let weights = alike(&levels(400), 13.0);
    let one = drawn(&weights, 2_000, 1);
    assert_eq!(one, drawn(&weights, 2_000, 1));
    let weights = Weights::of(&weights).unwrap();
    let paths: Vec<u32> = (0..2_000).rev().collect();
    let mut found = spread(4, &paths, |path| day_of(SEED, *path, 1, &weights));
    found.reverse();
    assert_eq!(found, one);
}

fn alike_in(one: &[usize], other: &[usize]) -> f64 {
    let same = one.iter().zip(other).filter(|(one, other)| one == other);
    same.count() as f64 / one.len() as f64
}

#[test]
fn another_path_another_run_and_another_seed_draw_days_of_their_own() {
    let weights = alike(&levels(400), 13.0);
    let one = drawn(&weights, 2_000, 1);
    assert!(alike_in(&one, &drawn(&weights, 2_000, 2)) < 0.03);
    let next: Vec<usize> = one.iter().skip(1).copied().collect();
    assert!(alike_in(&next, &one[..1_999]) < 0.03);
    let weights = Weights::of(&weights).unwrap();
    let other = (0..2_000).map(|path| day_of(SEED + 1, path, 1, &weights));
    assert!(alike_in(&one, &other.collect::<Vec<usize>>()) < 0.03);
}

#[test]
fn a_minute_later_nearly_every_path_keeps_its_past_day() {
    let levels = levels(1_000);
    for now in [11.0, 14.0, 21.0] {
        let before = drawn(&alike(&levels, now), 2_000, 0);
        let after = drawn(&alike(&levels, now * 1.001), 2_000, 0);
        assert!(alike_in(&before, &after) >= 0.95, "{now}");
        let fallen = drawn(&alike(&levels, now * 1.2), 2_000, 0);
        assert!(alike_in(&before, &fallen) < 0.8, "{now}");
    }
}

#[test]
fn a_day_unfit_for_the_run_is_passed_over_and_the_other_paths_keep_theirs() {
    let mut weights = alike(&levels(300), 14.0);
    let before = drawn(&weights, 2_000, 0);
    let unfit = before[0];
    weights[unfit] = 0.0;
    let after = drawn(&weights, 2_000, 0);
    assert!(!after.contains(&unfit));
    let others = before.iter().zip(&after).filter(|(one, _)| **one != unfit);
    assert!(others.clone().count() > 1_900);
    assert!(others.clone().all(|(one, other)| one == other));
}

#[test]
fn a_day_s_chance_hangs_on_the_largest_weight_and_not_on_the_size_of_them_all() {
    let weights = alike(&levels(300), 14.0);
    let largest = weights.iter().copied().fold(0.0, f64::max);
    let known = Weights::of(&weights).unwrap();
    let times: Vec<f64> = weights.iter().map(|weight| weight / largest).collect();
    assert_eq!(known.shares, times);
    assert!(known.shares.contains(&1.0));
    let small: Vec<f64> = weights.iter().map(|weight| weight / 1_024.0).collect();
    assert_eq!(drawn(&small, 2_000, 0), drawn(&weights, 2_000, 0));
}

#[test]
fn a_path_whose_tries_all_fail_still_gets_a_day_by_its_weight() {
    let mut weights = vec![0.0; 1_000_000];
    (weights[10], weights[999_998]) = (0.25, 0.75);
    let days = drawn(&weights, 400, 0);
    let last = days.iter().filter(|day| **day == 999_998).count();
    assert!(days.iter().all(|day| [10, 999_998].contains(day)));
    assert!((250..350).contains(&last), "{last}");
    let weights = Weights::of(&weights).unwrap();
    assert_eq!(weights.by_their_sum(1.0), 999_998);
    assert_eq!(weights.by_their_sum(0.0), 10);
}

#[test]
fn without_a_day_that_weighs_anything_nothing_can_be_drawn() {
    assert_eq!(Weights::of(&[]), None);
    assert_eq!(Weights::of(&[0.0, 0.0]), None);
}

#[test]
fn a_like_day_is_drawn_by_its_weight_and_by_how_far_apart_it_is() {
    let weights = Weights::of(&[1.0, 0.5, 1.0, 0.0]).unwrap();
    let apart = [0.0, 0.0, 2.0 * 4.0_f64.ln(), 0.0];
    let days = (0..100_000).map(|path| like_day_of((SEED, path, 2), &weights, |day| apart[day]));
    let mut counts = [0.0_f64; 4];
    days.for_each(|day| counts[day] += 1.0);
    for (count, expected) in counts.into_iter().zip([1.0, 0.5, 0.25, 0.0]) {
        let expected: f64 = 100_000.0 * expected / 1.75;
        assert!(
            (count - expected).abs() <= 4.0 * f64::sqrt(expected),
            "{counts:?}"
        );
    }
}

#[test]
fn where_no_day_is_like_enough_the_widths_grow_and_at_last_the_weights_alone_decide() {
    let weights = Weights::of(&[1.0; 200]).unwrap();
    let nearest = |far: f64| {
        let apart = |day: usize| far + 40.0 * day as f64;
        let days = (0..500).map(|path| like_day_of((SEED, path, 0), &weights, apart));
        days.filter(|day| *day < 5).count()
    };
    let (near, further, nowhere) = (nearest(0.0), nearest(100.0), nearest(f64::INFINITY));
    assert!(near > 490, "{near}");
    assert!((200..450).contains(&further), "{further}");
    assert!(nowhere < 40, "{nowhere}");
}
