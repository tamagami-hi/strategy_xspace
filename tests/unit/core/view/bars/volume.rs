use super::*;

fn unpriced(offset: i64, volume: Option<u64>) -> Sample {
    Sample {
        second: second(offset),
        ltp: None,
        volume,
    }
}

#[test]
fn an_unknown_ltp_before_the_bar_is_its_captured_volume_base() {
    let samples = [
        at(-2, 100, 1_000),
        unpriced(-1, Some(1_100)),
        at(0, 101, 1_200),
    ];
    assert_eq!(
        day_bars(DATE, minutes(1), CLOSE, samples),
        [bar(0, 60, [101, 101, 101, 101], Some(100), 59)]
    );
}

#[test]
fn an_unknown_ltp_at_the_window_end_keeps_volume_in_its_own_bar() {
    let samples = [
        at(-1, 100, 1_000),
        at(0, 101, 1_100),
        unpriced(59, Some(1_400)),
        at(60, 102, 1_500),
    ];
    assert_eq!(
        day_bars(DATE, minutes(1), CLOSE, samples),
        [
            bar(0, 60, [101, 101, 101, 101], Some(400), 59),
            bar(60, 120, [102, 102, 102, 102], Some(100), 59),
        ]
    );
}

#[test]
fn a_window_without_prices_advances_the_volume_base_without_a_zero_bar() {
    let samples = [
        at(-1, 100, 1_000),
        at(0, 101, 1_100),
        unpriced(60, Some(1_400)),
        unpriced(119, Some(1_600)),
        at(120, 103, 1_700),
    ];
    assert_eq!(
        day_bars(DATE, minutes(1), CLOSE, samples),
        [
            bar(0, 60, [101, 101, 101, 101], Some(100), 59),
            bar(120, 180, [103, 103, 103, 103], Some(100), 59),
        ]
    );
}

#[test]
fn a_counter_fall_then_recovery_inside_a_bar_keeps_its_volume_unknown() {
    let samples = [
        at(-1, 100, 1_000),
        at(0, 101, 1_500),
        at(10, 102, 1_200),
        at(20, 103, 1_800),
        at(60, 104, 1_900),
    ];
    assert_eq!(
        day_bars(DATE, minutes(1), CLOSE, samples),
        [
            bar(0, 60, [101, 103, 101, 103], None, 57),
            bar(60, 120, [104, 104, 104, 104], Some(100), 59),
        ]
    );
}

#[test]
fn a_counter_fall_on_an_unknown_ltp_stays_unknown_despite_recovery() {
    let samples = [
        at(-1, 100, 1_000),
        at(0, 101, 1_500),
        unpriced(10, Some(1_200)),
        at(20, 103, 1_800),
        at(60, 104, 1_900),
    ];
    assert_eq!(
        day_bars(DATE, minutes(1), CLOSE, samples),
        [
            bar(0, 60, [101, 103, 101, 103], None, 58),
            bar(60, 120, [104, 104, 104, 104], Some(100), 59),
        ]
    );
}

#[test]
fn an_unknown_ltp_with_unknown_volume_before_the_bar_is_not_skipped() {
    let samples = [at(-2, 100, 1_000), unpriced(-1, None), at(0, 101, 1_200)];
    assert_eq!(
        day_bars(DATE, minutes(1), CLOSE, samples),
        [bar(0, 60, [101, 101, 101, 101], None, 59)]
    );
}

#[test]
fn an_unknown_ltp_with_unknown_endpoint_volume_does_not_reuse_a_priced_second() {
    let samples = [
        at(-1, 100, 1_000),
        at(0, 101, 1_100),
        unpriced(59, None),
        at(60, 102, 1_500),
    ];
    assert_eq!(
        day_bars(DATE, minutes(1), CLOSE, samples),
        [
            bar(0, 60, [101, 101, 101, 101], None, 59),
            bar(60, 120, [102, 102, 102, 102], None, 59),
        ]
    );
}

#[test]
fn an_unknown_volume_observation_cannot_hide_a_captured_fall_and_recovery() {
    let samples = [
        at(-1, 100, 1_000),
        at(0, 101, 1_500),
        unpriced(10, None),
        unpriced(20, Some(1_200)),
        at(30, 103, 1_800),
    ];
    assert_eq!(
        day_bars(DATE, minutes(1), CLOSE, samples),
        [bar(0, 60, [101, 103, 101, 103], None, 58)]
    );
}
