use super::*;
use crate::whatif::walk::tests::Bell;

#[test]
fn a_way_by_hand_has_its_hours_its_way_back_its_range_and_its_size() {
    let mut logs = vec![0.0; 200];
    for (at, log) in logs.iter_mut().enumerate() {
        *log = match at {
            0..=50 => -0.0001 * at as f64,
            51..=150 => -0.005 + 0.00008 * (at - 50) as f64,
            _ => 0.003,
        };
    }
    let [worst, best, back, range, size] = whole(&logs);
    assert!((worst - 0.005).abs() < 1e-12);
    assert!((best - 0.0048).abs() < 1e-12);
    assert!((back - 0.005).abs() < 1e-12);
    assert!((range - 0.008).abs() < 1e-12);
    let by_hand = (50.0 * 0.0001_f64.powi(2) + 100.0 * 0.00008_f64.powi(2)).sqrt();
    assert!((size - by_hand).abs() < 1e-12);
    assert_eq!(whole(&[0.0]), [0.0; 5]);
}

#[test]
fn the_furthest_hour_is_that_of_trying_every_pair() {
    let mut bell = Bell::new(8);
    let mut level = 0.0;
    let mut next = |_| {
        level += bell.drawn();
        level
    };
    let logs: Vec<f64> = (0..300).map(&mut next).collect();
    let pairs = |sign: f64| {
        let from = (0..300).flat_map(|from| (from..300.min(from + 61)).map(move |to| (from, to)));
        from.map(|(from, to)| sign * (logs[to] - logs[from]))
            .fold(0.0_f64, f64::max)
    };
    let [worst, best, back, ..] = whole(&logs);
    assert!((worst - pairs(-1.0)).abs() < 1e-9 && (best - pairs(1.0)).abs() < 1e-9);
    let most = |of: &[f64]| of.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let least = |of: &[f64]| of.iter().copied().fold(f64::INFINITY, f64::min);
    let by_hand = (0..300).map(|at| {
        let (before, after) = (&logs[..=at], &logs[at..]);
        let down = (most(before) - logs[at]).min(most(after) - logs[at]);
        down.max((logs[at] - least(before)).min(logs[at] - least(after)))
    });
    assert!((back - by_hand.fold(0.0, f64::max)).abs() < 1e-9);
}

#[test]
fn a_path_that_ended_is_read_up_to_its_end() {
    let values = [1.0, 1.0, 2.0, f32::NAN, 4.0, f32::NAN];
    let columns = Columns::of(2, &values);
    assert_eq!(logs(&columns, 0).len(), 3);
    assert_eq!(logs(&columns, 1), [0.0]);
}
