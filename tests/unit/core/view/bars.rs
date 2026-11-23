use super::*;
use time::macros::{date, time};

const DATE: Date = date!(2026 - 10 - 29);
const ORIGIN: u64 = 1_793_245_500;
const CLOSE: u64 = ORIGIN + 22_500;

fn minutes(count: u16) -> Timeframe {
    Timeframe::Minutes(NonZeroU16::new(count).unwrap())
}

fn second(offset: i64) -> u64 {
    (ORIGIN as i64 + offset) as u64
}

fn at(offset: i64, ltp: i64, volume: u64) -> Sample {
    Sample {
        second: second(offset),
        ltp: Some(ltp),
        volume: Some(volume),
    }
}

fn bar(start: i64, end: i64, prices: [i64; 4], volume: Option<u64>, gapped: u32) -> Bar {
    Bar {
        start: second(start),
        end: second(end),
        open: prices[0],
        high: prices[1],
        low: prices[2],
        close: prices[3],
        volume,
        gapped,
        partial: false,
    }
}

fn volumes(bars: &[Bar]) -> Vec<Option<u64>> {
    bars.iter().map(|bar| bar.volume).collect()
}

#[test]
fn a_bar_holds_the_frames_after_its_start_up_to_its_end_as_a_broker_s_candle_does() {
    assert_eq!(unix_second(DATE, time!(09:15)), ORIGIN);
    assert_eq!(unix_second(DATE, time!(15:30)), CLOSE);
    let samples = [
        at(-2, 100, 1_000),
        at(0, 500, 1_010),
        at(1, 101, 1_020),
        at(30, 99, 1_040),
        at(60, 102, 1_100),
        at(61, 103, 1_130),
    ];
    assert_eq!(
        day_bars(DATE, minutes(1), CLOSE, samples),
        [
            bar(0, 60, [101, 102, 99, 102], Some(90), 57),
            bar(60, 120, [103, 103, 103, 103], Some(30), 59),
        ]
    );
    assert_eq!(
        day_bars(DATE, minutes(5), CLOSE, samples),
        [bar(0, 300, [101, 103, 99, 103], Some(120), 296)]
    );
    assert!(day_bars(DATE, minutes(1), CLOSE, [at(0, 100, 1_000)]).is_empty());
}

#[test]
fn open_and_close_are_the_first_and_last_ltp_and_high_and_low_are_over_them() {
    let samples = [
        at(10, 120, 0),
        at(20, 125, 0),
        at(30, 118, 0),
        at(40, 121, 0),
    ];
    let bars = day_bars(DATE, minutes(5), CLOSE, samples);
    assert_eq!(
        bars.iter()
            .map(|bar| [bar.open, bar.high, bar.low, bar.close])
            .collect::<Vec<_>>(),
        [[120, 125, 118, 121]]
    );
}

#[test]
fn a_second_whose_ltp_is_unknown_is_missing_from_its_bar() {
    let unknown = |offset| Sample {
        second: second(offset),
        ltp: None,
        volume: Some(1_300),
    };
    let samples = [
        at(1, 101, 1_000),
        unknown(2),
        at(3, 105, 1_200),
        unknown(61),
        unknown(62),
    ];
    assert_eq!(
        day_bars(DATE, minutes(1), CLOSE, samples),
        [bar(0, 60, [101, 105, 101, 105], None, 58)]
    );
}

#[test]
fn volume_is_the_change_since_the_last_captured_second_at_or_before_the_bar_s_start() {
    let samples = [
        at(-5, 100, 900),
        at(0, 100, 1_000),
        at(1, 101, 1_200),
        at(60, 102, 1_500),
        at(61, 103, 1_600),
        at(120, 104, 1_800),
        at(181, 105, 2_600),
    ];
    let bars = day_bars(DATE, minutes(1), CLOSE, samples);
    assert_eq!(
        bars.iter().map(|bar| bar.start).collect::<Vec<_>>(),
        [second(0), second(60), second(180)]
    );
    assert_eq!(volumes(&bars), [Some(500), Some(300), Some(800)]);
}

#[test]
fn a_first_bar_with_no_earlier_second_an_index_and_a_fall_have_volume_unknown() {
    let first = [at(1, 101, 1_200), at(10, 102, 1_500), at(61, 103, 1_600)];
    assert_eq!(
        volumes(&day_bars(DATE, minutes(1), CLOSE, first)),
        [None, Some(100)]
    );
    let index = first.map(|sample| Sample {
        volume: None,
        ..sample
    });
    assert_eq!(
        volumes(&day_bars(DATE, minutes(1), CLOSE, index)),
        [None, None]
    );
    let fall = [at(0, 100, 1_000), at(1, 101, 1_500), at(61, 102, 1_400)];
    assert_eq!(
        volumes(&day_bars(DATE, minutes(1), CLOSE, fall)),
        [Some(500), None]
    );
}

#[test]
fn an_empty_window_makes_no_bar_and_a_window_missing_seconds_is_gapped_by_their_count() {
    let mut samples = vec![at(1, 101, 1_000), at(60, 102, 1_010)];
    samples.extend((121..=180).map(|offset| at(offset, 103, 1_020 + offset as u64)));
    let bars = day_bars(DATE, minutes(1), CLOSE, samples);
    assert_eq!(
        bars.iter()
            .map(|bar| (bar.start, bar.gapped))
            .collect::<Vec<_>>(),
        [(second(0), 58), (second(120), 0)]
    );
}

#[test]
fn the_session_s_close_cuts_the_last_window_into_a_partial_bar_that_holds_the_close() {
    let mut samples = vec![at(0, 90, 0)];
    samples.extend((0..7).map(|k| at(k * 3_600 + 1, 100 + k, 0)));
    samples.extend([at(22_500, 200, 0), at(22_501, 300, 0), at(22_560, 400, 0)]);
    let bars = day_bars(DATE, minutes(60), CLOSE, samples.iter().copied());
    assert_eq!(bars.len(), 7);
    let last = bars[6];
    assert_eq!(
        last,
        Bar {
            partial: true,
            ..bar(21_600, 22_500, [106, 200, 106, 200], Some(0), 898)
        }
    );
    assert!(
        bars[..6]
            .iter()
            .all(|bar| !bar.partial && bar.gapped == 3_599)
    );
    let fives = day_bars(DATE, minutes(5), CLOSE, samples);
    let last_five = fives.last().unwrap();
    assert_eq!(
        (last_five.start, last_five.end, last_five.partial),
        (second(22_200), CLOSE, false)
    );
}

#[test]
fn a_session_bar_runs_from_09_15_to_the_close_and_is_never_cut() {
    let samples = [
        at(-10, 80, 0),
        at(0, 90, 0),
        at(1, 100, 0),
        at(100, 120, 0),
        at(22_500, 110, 0),
        at(22_501, 500, 0),
    ];
    assert_eq!(
        day_bars(DATE, Timeframe::Session, CLOSE, samples),
        [bar(0, 22_500, [100, 120, 100, 110], Some(0), 22_497)]
    );
    assert!(day_bars(DATE, Timeframe::Session, ORIGIN, samples).is_empty());
}

#[test]
fn every_timeframe_cuts_the_session_into_its_windows() {
    let samples: Vec<Sample> = (0..375).map(|k| at(k * 60 + 1, 100, 0)).collect();
    for count in [1u16, 3, 5, 10, 15, 30, 60] {
        let bars = day_bars(DATE, minutes(count), CLOSE, samples.iter().copied());
        let width = u64::from(count) * 60;
        let windows = 375usize.div_ceil(usize::from(count));
        assert_eq!(bars.len(), windows, "{count}m");
        for (k, found) in bars.iter().enumerate() {
            let start = ORIGIN + k as u64 * width;
            let end = (start + width).min(CLOSE);
            let captured = (end - start).div_ceil(60);
            let want = (
                start,
                end,
                (end - start - captured) as u32,
                end < start + width,
            );
            assert_eq!(
                (found.start, found.end, found.gapped, found.partial),
                want,
                "{count}m bar {k}"
            );
        }
    }
}

#[test]
fn a_bar_is_seen_only_from_the_second_of_its_last_frame() {
    let samples: Vec<Sample> = (-20..=1_000)
        .filter(|offset| offset % 7 != 3 && !(200..330).contains(offset))
        .map(|offset| {
            at(
                offset,
                2_000 + (offset * 37) % 101,
                (5_000 + offset * 3) as u64,
            )
        })
        .collect();
    let all = day_bars(DATE, minutes(1), CLOSE, samples.iter().copied());
    assert_eq!(all.len(), 16);
    for now in second(-30)..=second(1_030) {
        let seen = closed_by(&all, now);
        let known: Vec<Sample> = samples
            .iter()
            .copied()
            .filter(|sample| sample.second <= now)
            .collect();
        let rebuilt = day_bars(DATE, minutes(1), CLOSE, known);
        assert_eq!(seen, closed_by(&rebuilt, now), "{now}");
        assert!(seen.iter().all(|bar| bar.end <= now), "{now}");
        let next = all.get(seen.len());
        assert!(next.is_none_or(|bar| bar.end > now), "{now}");
    }
    let first = all[0];
    assert!(closed_by(&all, first.end - 1).is_empty());
    assert_eq!(closed_by(&all, first.end), [first]);
}

#[path = "bars/volume.rs"]
mod volume;
