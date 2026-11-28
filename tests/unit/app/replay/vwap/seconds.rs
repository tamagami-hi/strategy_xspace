use super::*;

const EARLY: u64 = 200;
const LATE: u64 = 700;

type Pair = ((i64, u64), (i64, u64));

const LOW_PAIR: Pair = ((12_000, 2_000), (6_000, 1_000));

fn quotes(high: Option<Pair>) -> Vec<Quote> {
    let ((low_call, low_put), mut held) = (LOW_PAIR, Vec::new());
    held.push(Quote {
        strike: LOW,
        call: low_call,
        put: low_put,
    });
    if let Some((call, put)) = high {
        held.push(Quote {
            strike: HIGH,
            call,
            put,
        });
    }
    held
}

fn frame(at: u64, within: u64, high: Option<Pair>) -> Frame {
    Frame {
        at,
        within,
        spot: NEAR_HIGH,
        quotes: quotes(high),
    }
}

fn absent_day() -> Vec<Frame> {
    vec![
        frame(0, WITHIN_A_SECOND, Some(((10_000, 1_000), (8_000, 500)))),
        frame(60, WITHIN_A_SECOND, Some(((10_100, 1_100), (8_100, 600)))),
        frame(61, WITHIN_A_SECOND, Some(((10_200, 1_200), (8_200, 650)))),
        frame(119, WITHIN_A_SECOND, None),
        frame(120, WITHIN_A_SECOND, Some(((10_300, 1_400), (8_300, 800)))),
        frame(121, WITHIN_A_SECOND, Some(((10_400, 1_500), (8_400, 900)))),
    ]
}

#[test]
fn a_leg_off_a_frames_axis_reads_nothing_there_as_its_chart_has_no_row_there() {
    let day = absent_day();
    let call = [
        None,
        Some(10_100.0),
        Some(10_150.0),
        Some(10_150.0),
        Some(10_225.0),
        Some(10_260.0),
    ];
    let put_fine = [
        None,
        Some(8_100.0),
        Some(1_220_000.0 / 150.0),
        Some(1_220_000.0 / 150.0),
        Some(2_465_000.0 / 300.0),
        Some(3_305_000.0 / 400.0),
    ];
    for width in [1, 5] {
        assert_near(
            &straddle(&day, HIGH, width),
            &added(&call, &put_fine),
            &format!("width {width}"),
        );
    }
    let put_minute = [
        None,
        Some(8_100.0),
        Some(1_220_000.0 / 150.0),
        Some(1_220_000.0 / 150.0),
        Some((810_000.0 + 24_800.0 / 3.0 * 200.0) / 300.0),
        Some((810_000.0 + 24_800.0 / 3.0 * 200.0 + 840_000.0) / 400.0),
    ];
    assert_near(
        &straddle(&day, HIGH, 60),
        &added(&call, &put_minute),
        "width 60",
    );
}

#[test]
fn two_frames_in_one_second_count_as_the_later_one_as_the_chart_keeps_it() {
    let mut early = worked();
    let mut second = frame_of(WORKED[2]);
    second.within = EARLY;
    second.quotes[1].call = (5_000, 1_250);
    second.quotes[1].put = (9_000, 650);
    early.insert(2, second);
    let mut expected = added(&HIGH_CALL_60, &HIGH_PUT_60);
    expected.insert(2, Some(20_100.0 / 3.0 + 26_100.0 / 3.0));
    assert_near(
        &straddle(&early, HIGH, 60),
        &expected,
        "a frame before the second's last",
    );
}

#[test]
fn a_second_takes_its_last_frames_price_and_the_volume_of_its_last_frame_with_the_strike() {
    let mut late = worked();
    let mut gone = frame_of(WORKED[2]);
    gone.within = LATE;
    gone.quotes.truncate(1);
    late.insert(3, gone);
    let call_minute = 30_100.0 / 3.0 * 400.0;
    let put_minute = 23_900.0 / 3.0 * 500.0;
    let expected = [
        None,
        Some(18_200.0),
        added(&HIGH_CALL_60, &HIGH_PUT_60)[2],
        Some(10_100.0 + 8_100.0),
        Some(30_100.0 / 3.0 + 23_900.0 / 3.0),
        Some((call_minute + 1_020_000.0) / 500.0 + (put_minute + 800_000.0) / 600.0),
        Some((call_minute + 3_100_000.0) / 700.0 + (put_minute + 23_600.0 / 3.0 * 500.0) / 1_000.0),
    ];
    assert_near(
        &straddle(&late, HIGH, 60),
        &expected,
        "the strike gone from the second's last frame",
    );
}
