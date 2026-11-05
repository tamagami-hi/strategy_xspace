use super::*;

const SCALE: f64 = 1e12;
const SECONDS: u64 = 23_101;
const DAYS: u64 = 100;
const STEP: f64 = 1e-4;
const SHOWN: [usize; 8] = [1, 5, 10, 30, 60, 120, 300, 600];
const TOLERANCE: f64 = 0.08;
const LONG: [usize; 5] = [1, 60, 300, 900, 1800];
const SESSION: usize = 22_500;
const QUARTER_HOUR: usize = 900;
const OPEN_VARIANCE: f64 = 3.0;
const CLOSE_VARIANCE: f64 = 2.0;
const FLAT_DAYS: usize = 400;
const FLAT_TOLERANCE: f64 = 0.05;
const BROKEN_RUNS: usize = 5;
const BROKEN_RUN: usize = 1_000;
const BROKEN_DAYS: usize = 60;

fn close(found: f64, expected: f64) {
    assert!(
        (found - expected).abs() <= 1e-12 * expected.abs().max(1e-12),
        "{found} against {expected}"
    );
}

fn seconds(spots: &[i64]) -> Vec<(u64, Option<i64>)> {
    (0_u64..)
        .zip(spots.iter().map(|spot| Some(*spot)))
        .collect()
}

fn signature(runs: &[Vec<i64>], intervals: &[usize]) -> Vec<DayPoint> {
    day_signature(runs, intervals).expect("a day with a one-second return")
}

struct Coin(u64);

impl Coin {
    fn sign(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        if (self.0 >> 33) & 1 == 0 { 1.0 } else { -1.0 }
    }
}

fn walked(coin: &mut Coin, noise: f64) -> Vec<(u64, Option<i64>)> {
    let mut walk = 0.0;
    (0..SECONDS)
        .map(|second| {
            walk += STEP * coin.sign();
            let seen = walk + noise * coin.sign();
            (second, Some((SCALE * seen.exp()).round() as i64))
        })
        .collect()
}

fn mean_per_one_second_return(noise: f64) -> Vec<f64> {
    let mut coin = Coin(0x9E37_79B9_7F4A_7C15);
    let mut totals = [Total::default(); SHOWN.len()];
    for _ in 0..DAYS {
        let points = signature(&unbroken_runs(walked(&mut coin, noise)), &SHOWN);
        for (total, point) in totals.iter_mut().zip(points) {
            *total = total.with(point);
        }
    }
    totals
        .iter()
        .map(|total| total.mean().unwrap() / (SECONDS - 1) as f64)
        .collect()
}

fn scaled_walk(coin: &mut Coin, steps: &[f64]) -> Vec<i64> {
    let mut walk = 0.0;
    let moved = steps.iter().map(|step| {
        walk += step * coin.sign();
        (SCALE * f64::exp(walk)).round() as i64
    });
    std::iter::once(SCALE as i64).chain(moved).collect()
}

fn line_of(totals: &[Total]) -> Vec<f64> {
    let means: Vec<f64> = totals.iter().map(|total| total.mean().unwrap()).collect();
    means.iter().map(|mean| mean / means[0]).collect()
}

fn assert_flat(intervals: &[usize], totals: &[Total], tolerance: f64) {
    for (interval, ratio) in intervals.iter().zip(line_of(totals)) {
        assert!(
            (ratio - 1.0).abs() < tolerance,
            "{interval} s reads {ratio} of the 1-second point"
        );
    }
}

fn counted(totals: &mut [Total], points: Vec<DayPoint>) {
    for (total, point) in totals.iter_mut().zip(points) {
        *total = total.with(point);
    }
}

#[test]
fn a_series_worked_by_hand_gives_each_interval_its_realised_variance() {
    let runs = unbroken_runs(seconds(&[100, 110, 121, 110]));
    let step = 1.1_f64.ln().powi(2);
    let points = signature(&runs, &[1, 2, 3, 4]);
    let returns: Vec<u64> = points.iter().map(|point| point.returns).collect();
    assert_eq!(returns, [3, 2, 1, 0]);
    close(points[0].realised_variance, 3.0 * step);
    close(points[1].realised_variance, (5.0 + 1.0) / 2.0 * step);
    close(points[2].realised_variance, (1.0 + 1.0 + 5.0) / 3.0 * step);
    close(
        points[3].realised_variance,
        (1.0 + 1.0 + 5.0 + 1.0) / 4.0 * step,
    );
}

#[test]
fn an_interval_above_a_second_is_the_mean_over_all_its_offsets() {
    let runs = unbroken_runs(seconds(&[100, 110, 100, 110, 100, 110, 100]));
    let step = 1.1_f64.ln().powi(2);
    let points = signature(&runs, &[1, 2, 3]);
    close(points[0].realised_variance, 6.0 * step);
    close(points[1].realised_variance, (0.0 + 2.0) / 2.0 * step);
    close(points[2].realised_variance, (2.0 + 2.0 + 2.0) / 3.0 * step);
}

#[test]
fn one_jump_counts_once_at_every_interval_wherever_it_falls() {
    let length = 4_000;
    let jump = 1.001_f64.ln().powi(2);
    for at in [0, 1, 899, length / 2, length - 2, length - 1] {
        let mut spots = vec![1_000_000_000_000_i64; at + 1];
        spots.resize(length + 1, 1_001_000_000_000);
        for (point, interval) in signature(&[spots], &INTERVALS).iter().zip(INTERVALS) {
            let found = point.realised_variance;
            assert!(
                (found / jump - 1.0).abs() < 1e-9,
                "a jump at {at} reads {found} at {interval} s against {jump}"
            );
        }
    }
}

#[test]
fn a_noiseless_series_with_unequal_open_and_close_variance_stays_flat() {
    let steps: Vec<f64> = (0..SESSION)
        .map(|second| match second {
            at if at < QUARTER_HOUR => STEP * OPEN_VARIANCE.sqrt(),
            at if at >= SESSION - QUARTER_HOUR => STEP * CLOSE_VARIANCE.sqrt(),
            _ => STEP,
        })
        .collect();
    let mut coin = Coin(0x9E37_79B9_7F4A_7C15);
    let mut totals = [Total::default(); LONG.len()];
    for _ in 0..FLAT_DAYS {
        let run = scaled_walk(&mut coin, &steps);
        counted(&mut totals, signature(&[run], &LONG));
    }
    assert_flat(&LONG, &totals, FLAT_TOLERANCE);
}

#[test]
fn every_interval_averages_the_same_days_whatever_their_gaps() {
    let unbroken = vec![STEP; SESSION];
    let piece = vec![STEP; BROKEN_RUN];
    let mut coin = Coin(0x9E37_79B9_7F4A_7C15);
    let mut totals = [Total::default(); LONG.len()];
    for _ in 0..BROKEN_DAYS {
        counted(
            &mut totals,
            signature(&[scaled_walk(&mut coin, &unbroken)], &LONG),
        );
        let runs: Vec<Vec<i64>> = (0..BROKEN_RUNS)
            .map(|_| scaled_walk(&mut coin, &piece))
            .collect();
        counted(&mut totals, signature(&runs, &LONG));
    }
    let days: Vec<u64> = totals.iter().map(|total| total.days).collect();
    assert_eq!(days, [2 * BROKEN_DAYS as u64; LONG.len()]);
    assert_flat(&LONG, &totals, TOLERANCE);
}

#[test]
fn a_second_never_captured_breaks_the_return() {
    let samples = [
        (10, Some(100)),
        (11, Some(110)),
        (13, Some(200)),
        (14, Some(220)),
    ];
    let runs = unbroken_runs(samples);
    assert_eq!(runs, [vec![100, 110], vec![200, 220]]);
    let step = 1.1_f64.ln().powi(2);
    let points = signature(&runs, &[1, 2, 3]);
    let returns: Vec<u64> = points.iter().map(|point| point.returns).collect();
    assert_eq!(returns, [2, 0, 0]);
    for point in points {
        close(point.realised_variance, 2.0 * step);
    }
}

#[test]
fn an_unknown_spot_breaks_the_return_and_is_never_carried() {
    let samples = [
        (0, Some(100)),
        (1, Some(110)),
        (2, None),
        (3, Some(110)),
        (4, Some(121)),
        (5, Some(-5)),
    ];
    assert_eq!(unbroken_runs(samples), [vec![100, 110], vec![110, 121]]);
}

#[test]
fn a_gap_keeps_every_second_on_its_own_side_of_it() {
    let mut samples = seconds(&[100, 110, 121]);
    samples.extend([(4, Some(121)), (5, Some(133)), (6, Some(146))]);
    let runs = unbroken_runs(samples);
    let points = signature(&runs, &[1, 2]);
    assert_eq!(points[0].returns, 4);
    assert_eq!(points[1].returns, 2);
    let square = |ratio: f64| ratio.ln().powi(2);
    let first = square(1.21) + 2.0 * square(1.1);
    let second = square(146.0 / 121.0) + square(133.0 / 121.0) + square(146.0 / 133.0);
    close(points[1].realised_variance, (first + second) / 2.0);
}

#[test]
fn a_day_with_no_two_adjacent_known_seconds_has_no_point() {
    let runs = unbroken_runs([(0, Some(100)), (2, Some(110)), (4, None)]);
    assert_eq!(day_signature(&runs, &[1, 2]), None);
}

#[test]
fn the_days_weigh_equally() {
    let first = DayPoint {
        returns: 10,
        realised_variance: 1.0,
    };
    let second = DayPoint {
        returns: 30,
        realised_variance: 3.0,
    };
    let total = Total::default().with(first).with(second);
    assert_eq!(total.days, 2);
    assert_eq!(total.returns, 40);
    assert_eq!(total.mean(), Some(2.0));
    assert_eq!(Total::default().mean(), None);
}

#[test]
fn a_pure_random_walk_gives_a_flat_line() {
    let variance = STEP * STEP;
    for (interval, found) in SHOWN.iter().zip(mean_per_one_second_return(0.0)) {
        assert!(
            (found / variance - 1.0).abs() < TOLERANCE,
            "{interval} s: {found} against {variance}"
        );
    }
}

#[test]
fn noise_of_known_variance_raises_each_interval_by_twice_it_over_k() {
    let (variance, noise) = (STEP * STEP, STEP * STEP);
    for (interval, found) in SHOWN.iter().zip(mean_per_one_second_return(STEP)) {
        let expected = variance + 2.0 * noise / *interval as f64;
        assert!(
            (found / expected - 1.0).abs() < TOLERANCE,
            "{interval} s: {found} against {expected}"
        );
    }
}
