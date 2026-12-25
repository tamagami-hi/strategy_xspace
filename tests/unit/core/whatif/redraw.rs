use super::*;

fn counts(days: usize, redraws: usize, seed: u64) -> Vec<Vec<u32>> {
    let mut held = Vec::new();
    drawn(days, redraws, seed, |counts| held.push(counts.to_vec()));
    held
}

#[test]
fn a_redraw_takes_as_many_whole_days_as_there_are_and_the_same_seed_the_same_ones() {
    let first = counts(40, 300, 9);
    assert_eq!(first.len(), 300);
    assert!(first.iter().all(|counts| counts.iter().sum::<u32>() == 40));
    assert_eq!(first, counts(40, 300, 9));
    assert_ne!(first, counts(40, 300, 10));
    let left_out = first.iter().flatten().filter(|count| **count == 0).count();
    let share = left_out as f64 / (40.0 * 300.0);
    assert!((share - 0.363).abs() < 0.02, "{share}");
}

#[test]
fn a_gain_of_every_day_is_always_above_zero_and_one_of_chance_about_half_the_time() {
    let share = |gains: &[f64]| share_above_zero(gains, 1_000, 3).unwrap();
    assert_eq!(share(&[0.1; 30]), 1.0);
    assert_eq!(share(&[0.0; 30]), 0.0);
    let even: Vec<f64> = (0..60)
        .map(|at| if at % 2 == 0 { 1.0 } else { -1.0 })
        .collect();
    assert!((share(&even) - 0.5).abs() < 0.08, "{}", share(&even));
    assert_eq!(share_above_zero(&[], 1_000, 3), None);
}

#[test]
fn the_middle_90_leaves_out_five_of_a_hundred_on_each_side() {
    let values: Vec<f64> = (1..=100).rev().map(f64::from).collect();
    assert_eq!(middle_90(values), Some([6.0, 95.0]));
    assert_eq!(middle_90(vec![2.5]), Some([2.5, 2.5]));
    assert_eq!(middle_90(Vec::new()), None);
}
