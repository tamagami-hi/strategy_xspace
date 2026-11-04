use super::RealisedVol;

const EVERY: u32 = 60;

fn warmed() -> (RealisedVol, f64) {
    let mut vol = RealisedVol::new(2, EVERY);
    assert_eq!(vol.push(Some(100.0), 0), None);
    assert_eq!(vol.push(Some(101.0), 60), None);
    let known = vol.push(Some(103.0), 120).unwrap();
    (vol, known)
}

#[test]
fn the_deviation_is_the_sample_deviation_of_the_last_returns() {
    let (_, known) = warmed();
    let (first, second) = ((101.0f64 / 100.0).ln(), (103.0f64 / 101.0).ln());
    let expected = (second - first).abs() / 2f64.sqrt();
    assert!(
        (known - expected).abs() < 1e-15,
        "{known} against {expected}"
    );
}

#[test]
fn an_unknown_sample_reads_unknown_and_the_next_known_second_reads_the_last_sample_again() {
    let (mut vol, known) = warmed();
    assert_eq!(vol.push(None, 150), None);
    assert_eq!(vol.push(Some(103.5), 170), Some(known));
}

#[test]
fn a_gap_books_no_return_and_stays_unknown_until_the_window_is_whole_again() {
    let (mut vol, _) = warmed();
    assert_eq!(vol.push(Some(150.0), 720), None);
    assert_eq!(vol.push(Some(151.0), 780), None);
    let known = vol.push(Some(153.0), 840).unwrap();
    let (first, second) = ((151.0f64 / 150.0).ln(), (153.0f64 / 151.0).ln());
    let expected = (second - first).abs() / 2f64.sqrt();
    assert!(
        (known - expected).abs() < 1e-15,
        "{known} against {expected}"
    );
}

#[test]
fn a_sample_a_little_late_is_still_one_step() {
    let (mut vol, _) = warmed();
    assert!(vol.push(Some(104.0), 185).is_some());
}
