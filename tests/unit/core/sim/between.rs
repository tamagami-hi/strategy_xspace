use super::Between;

#[test]
fn the_fraction_is_where_the_difference_reached_zero() {
    let crossed = Between::crossing(100, -1.329, 0.64).unwrap();
    assert_eq!(crossed.from, 100);
    assert!((crossed.fraction - 0.675).abs() < 1e-3, "{crossed:?}");
    let below = Between::crossing(100, 30.0, -10.0).unwrap();
    assert!((below.fraction - 0.75).abs() < 1e-12);
}

#[test]
fn a_difference_that_was_already_zero_crosses_at_the_previous_frame() {
    assert_eq!(
        Between::crossing(7, 0.0, 5.0),
        Some(Between {
            from: 7,
            fraction: 0.0
        })
    );
}

#[test]
fn no_crossing_between_two_frames_on_one_side_or_unknown_is_none() {
    assert_eq!(Between::crossing(7, 2.0, 5.0), None);
    assert_eq!(Between::crossing(7, -2.0, -5.0), None);
    assert_eq!(Between::crossing(7, f64::NAN, 5.0), None);
    assert_eq!(Between::crossing(7, -2.0, f64::INFINITY), None);
}
