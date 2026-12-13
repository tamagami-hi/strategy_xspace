use super::*;
use crate::clock::unix_second;
use time::macros::{date, time};

const DAY: Date = date!(2026 - 07 - 28);

fn minute_frames(skip: Option<u64>) -> Vec<(u64, Option<i64>)> {
    let fifteen = unix_second(DAY, time!(15:00));
    let start = fifteen - 30 * 60;
    (0..60u64)
        .filter(|minute| Some(*minute) != skip)
        .flat_map(|minute| {
            let begins = start + minute * 60;
            let close = 2_500_000 + 100 * (minute as i64 % 2);
            [
                (begins + 15, Some(9_999_999)),
                (begins + 30, Some(1)),
                (begins + 45, Some(9_999_999)),
                (begins + 60, Some(close)),
            ]
        })
        .collect()
}

fn closes(second: u64) -> bool {
    second.is_multiple_of(60)
}

#[test]
fn on_candles_the_proxy_is_the_mean_of_the_30_minute_closes_from_15_00_to_15_30() {
    let close = unix_second(DAY, time!(15:30));
    let open = unix_second(DAY, time!(09:15));
    let proxy = minute_proxy(DAY, (open, close, close), minute_frames(None), closes).unwrap();
    assert_eq!(proxy.kind, ProxyKind::Mean30Minutes);
    assert_eq!(proxy.counted, Counted::Minutes);
    assert_eq!((proxy.captured, proxy.expected), (30, 30));
    assert_eq!(proxy.sum_paise, Some(30 * 2_500_000 + 1_500));
    assert_eq!(proxy.price_paise, Some(2_500_050));
    assert_eq!(proxy.first_second, unix_second(DAY, time!(15:00)));
    assert_eq!(proxy.last_second, Some(close));
}

#[test]
fn a_missing_minute_is_counted_out_of_30_and_the_mean_is_of_the_rest() {
    let close = unix_second(DAY, time!(15:30));
    let open = unix_second(DAY, time!(09:15));
    let without = minute_frames(Some(31));
    let proxy = minute_proxy(DAY, (open, close, close), without, closes).unwrap();
    assert_eq!((proxy.captured, proxy.expected), (29, 30));
    assert_eq!(proxy.sum_paise, Some(29 * 2_500_000 + 1_400));
    assert_eq!(proxy.price_paise, Some(2_500_048));
}

#[test]
fn on_a_last_spot_day_candles_settle_as_frames_do() {
    let date = date!(2026 - 09 - 01);
    let close = unix_second(date, time!(15:40));
    let open = unix_second(date, time!(09:15));
    let frames = [(close - 15, Some(2_500_100)), (close, Some(2_500_200))];
    let proxy = minute_proxy(date, (open, close, close), frames, closes).unwrap();
    assert_eq!(proxy, spot_proxy(date, open, close, close, frames).unwrap());
    assert_eq!(proxy.counted, Counted::Seconds);
}
