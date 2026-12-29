use super::*;

#[test]
fn five_thousand_at_the_open_fall_with_the_time_left_to_two_thousand_and_stay_there() {
    let at = [(375, 5_000), (370, 4_900), (345, 4_600), (300, 4_000)];
    let later = [(225, 3_000), (157, 2_000), (150, 2_000), (15, 2_000)];
    for (left, paths) in at.into_iter().chain(later) {
        assert_eq!(paths_for(left), paths, "{left} minutes left");
    }
    assert_eq!(paths_for(400), 5_000);
    assert_eq!(paths_for(0), 2_000);
    let all: Vec<usize> = (0..=375).map(paths_for).collect();
    assert!(all.is_sorted());
    assert!(all.iter().all(|paths| paths % 100 == 0));
}

#[test]
fn an_edge_is_read_as_exactly_in_points_all_the_morning() {
    let error = |left: usize| (left as f64 / paths_for(left) as f64).sqrt();
    let whole = error(375);
    for left in 160..=375 {
        assert!((error(left) / whole - 1.0).abs() < 0.03, "{left}");
    }
    assert!((15..150).all(|left| error(left) < whole));
}
