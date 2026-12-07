use crate::candles::read::read_chain;
use crate::candles::support::{OVERLAP_CHAIN, WIDE_CHAIN, ohlc, place};

#[test]
fn the_overlap_chain_holds_its_strikes_spot_and_vix_as_written() {
    let day = read_chain(&ohlc(), &place(OVERLAP_CHAIN)).unwrap();
    let first = &day.reading.frames[0];
    assert_eq!(
        first.strikes,
        vec![2_410_000, 2_415_000, 2_420_000, 2_425_000, 2_430_000]
    );
    assert_eq!(first.width(), 5);
    let spot = first.spot;
    assert_eq!(
        (
            spot.open(),
            spot.high(),
            spot.low(),
            spot.close(),
            spot.volume(),
            spot.oi()
        ),
        (
            Some(2_420_000),
            Some(2_420_150),
            Some(2_419_900),
            Some(2_420_040),
            Some(0),
            None
        )
    );
    assert_eq!(first.vix.close(), Some(1_290));
    assert_eq!(first.calls[2].close(), Some(9_000 - 4_000 + 40));
    assert_eq!(first.puts[2].delta(), Some(-0.5));
    assert_eq!(day.header.underlying, "NIFTY");
    assert_eq!(day.header.expiry_date.to_string(), "2026-11-03");
    let minutes: Vec<u64> = day
        .reading
        .frames
        .iter()
        .map(|f| (f.timestamp_ms - first.timestamp_ms) / 60_000)
        .collect();
    assert_eq!(minutes, vec![0, 1, 2, 3, 4, 6, 7, 8, 9, 10]);
}

#[test]
fn the_wide_chain_keeps_one_axis_of_101_strikes_all_day() {
    let day = read_chain(&ohlc(), &place(WIDE_CHAIN)).unwrap();
    let frames = &day.reading.frames;
    assert_eq!(frames.len(), 375);
    assert!(
        frames
            .iter()
            .all(|f| f.strikes == frames[0].strikes && f.width() == 101)
    );
    assert_eq!(frames[1].calls[0].close(), None);
    assert_eq!(
        frames[15].calls[0].close(),
        Some(50_000 + 50 * 10_000 + 15 * 20 + 40)
    );
    assert_eq!(frames[15].calls[0].iv(), None);
    assert_eq!(frames[1].calls[50].iv(), Some(13.0 + 2.0 * 0.25));
}
