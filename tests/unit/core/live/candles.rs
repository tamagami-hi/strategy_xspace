use super::*;
use crate::live::recorder::Recorder;
use crate::live::support::*;

const NEAR: i64 = 2_455_000;

fn read(running: &Running, until: u64) -> RunningDay {
    let mut recorder = Recorder::of(running.path().to_path_buf(), asked());
    let minutes = recorder.read_on(until).unwrap();
    let mut day = RunningDay::begun(*recorder.day().unwrap());
    for minute in minutes {
        day.add(minute);
    }
    day
}

fn morning() -> (Running, RunningDay) {
    let running = Running::empty();
    running.write(1, &raw_of(&every_second(0, 190), EXPIRY));
    let day = read(&running, after(3) + 5);
    (running, day)
}

fn prices(cell: Cell) -> [Option<i64>; 4] {
    [cell.open(), cell.high(), cell.low(), cell.close()]
}

#[test]
fn a_minute_s_candles_are_those_of_its_own_seconds() {
    let (_running, day) = morning();
    let candles = RunningCandles::default().day(&day, u64::MAX);
    assert_eq!(candles.seconds(), [after(1), after(2), after(3)]);
    assert_eq!(candles.expiry().unwrap().to_string(), EXPIRY);
    let of = |from: i64| [from, from + 3 * 59, from, from + 3 * 59].map(Some);
    assert_eq!(prices(candles.spot(0)), of(NEAR));
    assert_eq!(prices(candles.spot(1)), of(NEAR + 3 * 60));
    assert_eq!(candles.vix(1).close(), Some(1_200 + 119));
    assert_eq!(candles.spot(1).volume(), None);
}

#[test]
fn an_option_s_candle_holds_what_traded_in_the_minute_and_nothing_where_nothing_did() {
    let (_running, day) = morning();
    let candles = RunningCandles::default().day(&day, u64::MAX);
    let strikes = candles.strikes().to_vec();
    assert_eq!(strikes.len(), 6);
    let leg = |frame, side, at| candles.leg(frame, side, at).unwrap();
    let first = leg(0, Side::Call, 0);
    assert_eq!(prices(first), [10_001, 10_040, 10_001, 10_040].map(Some));
    assert_eq!(first.volume(), Some(75 * 40));
    assert_eq!(leg(1, Side::Call, 0), Cell::default());
    let second = leg(1, Side::Put, 1);
    assert_eq!(second.close(), Some(10_110 + 119));
    assert_eq!(second.volume(), Some(75 * 60));
    for frame in 0..candles.len() {
        let minute = day.minute(candles.second(frame)).unwrap();
        for (at, strike) in strikes.iter().enumerate() {
            let place = minute.strikes.binary_search(strike).ok();
            let sides = [(Side::Call, &minute.calls), (Side::Put, &minute.puts)];
            for (side, closes) in sides {
                let close = place.and_then(|place| closes[place]);
                assert_eq!(leg(frame, side, at).close(), close, "{frame} {strike}");
            }
        }
    }
}

#[test]
fn a_price_that_stands_from_the_minute_before_is_no_trade_of_this_one() {
    let traded_again = |second: i64| {
        let mut legs = legs_at(second, 0);
        if second >= 90 {
            legs[0].1.ltp = 10_500 + second;
            legs[0].1.volume = 75 * (40 + second - 89);
        }
        let millis = (open() + second as u64) * 1_000;
        crate::archive::support::vix_frame(millis, indices_at(second, 0), &legs)
    };
    let running = Running::empty();
    let frames: Vec<Vec<u8>> = (0..125).map(traded_again).collect();
    running.write(1, &raw_of(&frames, EXPIRY));
    let day = read(&running, after(2) + 5);
    let candles = RunningCandles::default().day(&day, u64::MAX);
    let cell = candles.leg(1, Side::Call, 0).unwrap();
    assert_eq!(prices(cell), [10_590, 10_619, 10_590, 10_619].map(Some));
    assert_eq!(cell.volume(), Some(75 * 30));
}

#[test]
fn a_missing_minute_is_left_out_and_the_day_is_cut_where_it_is_asked_to_end() {
    let running = Running::empty();
    running.write(1, &raw_of(&a_morning(), EXPIRY));
    let day = read(&running, after(7) + 5);
    let mut candles = RunningCandles::default();
    let whole = candles.day(&day, u64::MAX);
    let held: Vec<u64> = day.minutes().map(|minute| minute.ends).collect();
    assert_eq!(whole.seconds(), held);
    assert!(!day.missing(after(7)).is_empty());
    let cut = candles.day(&day, after(2));
    assert_eq!(cut.seconds(), [after(1), after(2)]);
}
