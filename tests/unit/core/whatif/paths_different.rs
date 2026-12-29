use super::*;
use crate::whatif::behind::Run;
use crate::whatif::dice::{Weights, day_of};

fn drawn(taken: Vec<u32>) -> RunDrawn {
    RunDrawn {
        run: Run { from: 60, to: 120 },
        days: 0,
        smile_days: 0,
        smiles: taken.clone(),
        taken,
    }
}

fn by_weight(weights: &[f64], seed: u64) -> f64 {
    let weights = Weights::of(weights).unwrap();
    let day = |path| day_of(seed, path, 0, &weights) as u32;
    drawn((0..5_000).map(day).collect()).different_days()
}

#[test]
fn one_day_counts_as_one_and_no_day_twice_as_more_than_can_be_told() {
    assert_eq!(drawn(vec![7; 200]).different_days(), 1.0);
    assert_eq!(drawn(vec![7, 7, 9, 9]).different_days(), 3.0);
    assert!(drawn((0..200).collect()).different_days().is_infinite());
}

#[test]
fn days_of_one_weight_count_each_and_a_heavy_one_makes_them_fewer() {
    let near = |found: f64, wanted: f64| {
        assert!((found / wanted - 1.0).abs() < 0.05, "{found} {wanted}");
    };
    near(by_weight(&[1.0; 400], 3), 400.0);
    let mut weights = vec![1.0; 100];
    weights.push(100.0);
    near(by_weight(&weights, 5), 1.0 / (0.25 + 100.0 / 40_000.0));
}
