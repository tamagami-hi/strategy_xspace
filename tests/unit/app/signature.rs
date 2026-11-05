use super::*;

const SCALE: f64 = 1e12;
const SECONDS: u64 = 23_101;
const DAYS: u64 = 100;
const STEP: f64 = 1e-4;
const SHOWN: [usize; 8] = [1, 5, 10, 30, 60, 120, 300, 600];
const TOLERANCE: f64 = 0.08;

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

fn point(points: &[Option<DayPoint>], at: usize) -> DayPoint {
    points[at].expect("a point")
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
        let points = day_signature(&unbroken_runs(walked(&mut coin, noise)), &SHOWN);
        for (total, point) in totals.iter_mut().zip(points) {
            *total = total.with(point);
        }
    }
    totals
        .iter()
        .map(|total| total.mean().unwrap() / (SECONDS - 1) as f64)
        .collect()
}

#[test]
fn a_series_worked_by_hand_gives_each_interval_its_realised_variance() {
    let runs = unbroken_runs(seconds(&[100, 110, 121, 110]));
    let step = 1.1_f64.ln();
    let points = day_signature(&runs, &[1, 2, 3, 4]);
    assert_eq!(point(&points, 0).returns, 3);
    close(point(&points, 0).realised_variance, 3.0 * step * step);
    assert_eq!(point(&points, 1).returns, 2);
    close(point(&points, 1).realised_variance, 3.0 * step * step);
    assert_eq!(point(&points, 2).returns, 1);
    close(point(&points, 2).realised_variance, step * step);
    assert_eq!(points[3], None);
}

#[test]
fn an_interval_above_a_second_is_the_mean_over_all_its_offsets() {
    let runs = unbroken_runs(seconds(&[100, 110, 100, 110, 100, 110, 100]));
    let step = 1.1_f64.ln();
    let points = day_signature(&runs, &[1, 2, 3]);
    close(point(&points, 0).realised_variance, 6.0 * step * step);
    close(point(&points, 1).realised_variance, 0.0);
    let offsets = (2.0 + 1.0 + 1.0) / 3.0 * step * step;
    let covered = 6.0 / 4.0;
    close(point(&points, 2).realised_variance, offsets * covered);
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
    let step = 1.1_f64.ln();
    let points = day_signature(&runs, &[1, 2, 3]);
    assert_eq!(point(&points, 0).returns, 2);
    close(point(&points, 0).realised_variance, 2.0 * step * step);
    assert_eq!(points[1], None);
    assert_eq!(points[2], None);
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
fn a_gap_takes_only_the_returns_across_it_and_keeps_the_scale() {
    let mut samples = seconds(&[100, 110, 121]);
    samples.extend([(4, Some(121)), (5, Some(133)), (6, Some(146))]);
    let runs = unbroken_runs(samples);
    let points = day_signature(&runs, &[1, 2]);
    assert_eq!(point(&points, 0).returns, 4);
    assert_eq!(point(&points, 1).returns, 2);
    let squares: f64 = [121.0 / 100.0, 146.0 / 121.0]
        .iter()
        .map(|ratio: &f64| ratio.ln().powi(2))
        .sum();
    close(
        point(&points, 1).realised_variance,
        4.0 / (2.0 * 2.0) * squares,
    );
}

#[test]
fn a_day_with_no_two_adjacent_known_seconds_has_no_point() {
    let runs = unbroken_runs([(0, Some(100)), (2, Some(110)), (4, None)]);
    assert_eq!(day_signature(&runs, &[1, 2]), [None, None]);
}

#[test]
fn the_days_weigh_equally_and_a_day_without_a_point_is_not_counted() {
    let first = Some(DayPoint {
        returns: 10,
        realised_variance: 1.0,
    });
    let second = Some(DayPoint {
        returns: 30,
        realised_variance: 3.0,
    });
    let total = Total::default().with(first).with(None).with(second);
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
