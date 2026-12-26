use super::*;

fn day(steps: impl Fn(usize) -> f64) -> Vec<f64> {
    let mut log = 0.0;
    let mut logs = vec![0.0];
    for at in 1..=375 {
        log += steps(at);
        logs.push(log);
    }
    logs
}

#[test]
fn an_hour_after_a_fall_is_told_from_one_after_a_quiet_hour() {
    let falls = 31..=90;
    let logs = day(|at| match at {
        at if falls.contains(&at) => -0.02,
        at if at <= 150 => 0.03 * if at % 2 == 0 { 1.0 } else { -1.0 },
        _ => 0.01 * if at % 2 == 0 { 1.0 } else { -1.0 },
    });
    let usual = |from: usize, to: usize| ((to - from) as f64 / 60.0).sqrt();
    let mut found = HoursAfter::default();
    found.add(&logs[30..], (30, &[90, 200]), usual);
    let size = |step: f64| step * 60.0_f64.sqrt();
    let (sum, count) = found.every[FALL];
    assert_eq!(count, 1.0);
    assert!((sum - size(0.03)).abs() < 1e-9);
    assert_eq!(found.every[RISE].1, 0.0);
    assert_eq!(found.every[QUIET].1, 7.0);
    assert_eq!(found.at_a_join[FALL], found.every[FALL]);
    assert_eq!(found.at_a_join[QUIET].1, 0.0);
    let mut later = HoursAfter::default();
    later.add(&logs[60..], (60, &[]), usual);
    assert_eq!((later.every[FALL].1, later.every[QUIET].1), (0.0, 7.0));
}

#[test]
fn days_are_added_up_and_the_three_ratios_are_of_the_means() {
    let one = HoursAfter {
        every: [(3.0, 2.0), (4.0, 4.0), (1.0, 1.0)],
        at_a_join: [(1.0, 1.0); 3],
    };
    let both = one.joined(&one, 0.5);
    assert_eq!(both.every[FALL], (4.5, 3.0));
    assert_eq!(beside(&both.every), [1.5, 1.0, 1.5]);
}
