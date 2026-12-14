use super::settle::{Counted, ProxyKind, ProxySource, SpotProxy};
use crate::clock::unix_second;
use time::Date;
use time::macros::time;

const MINUTES_EXPECTED: u32 = 30;

pub fn spot_proxy(
    date: Date,
    open: u64,
    close: u64,
    now: u64,
    samples: impl IntoIterator<Item = (u64, Option<i64>)>,
) -> Option<SpotProxy> {
    if now < close {
        return None;
    }
    let kind = ProxyKind::on(date);
    let (first, after, expected) = match kind {
        ProxyKind::Mean30Minutes => (
            unix_second(date, time!(15:00)),
            unix_second(date, time!(15:30)),
            1_800,
        ),
        ProxyKind::LastSpot => (
            open,
            close.saturating_add(1),
            u32::try_from(close.checked_sub(open)?.checked_add(1)?).ok()?,
        ),
    };
    let window = samples
        .into_iter()
        .filter(|(second, _)| *second >= first && *second < after && *second <= close);
    let counted = Counted::Seconds;
    Some(averaged(
        (date, close, kind),
        (first, expected, counted),
        window,
    ))
}

pub fn minute_proxy(
    date: Date,
    (open, close, now): (u64, u64, u64),
    frames: impl IntoIterator<Item = (u64, Option<i64>)>,
    (closes, counted): (impl Fn(u64) -> bool, Counted),
) -> Option<SpotProxy> {
    let kind = ProxyKind::on(date);
    if kind == ProxyKind::LastSpot {
        return spot_proxy(date, open, close, now, frames);
    }
    if now < close {
        return None;
    }
    let first = unix_second(date, time!(15:00));
    let last = unix_second(date, time!(15:30));
    let held = |second: &u64| *second > first && *second <= last && *second <= close;
    let expected = match counted {
        Counted::Bars => (first..=last).filter(held).filter(|s| closes(*s)).count() as u32,
        _ => MINUTES_EXPECTED,
    };
    let window = frames
        .into_iter()
        .filter(|(second, _)| held(second) && closes(*second));
    Some(averaged(
        (date, close, kind),
        (first, expected, counted),
        window,
    ))
}

fn averaged(
    (date, close, kind): (Date, u64, ProxyKind),
    (first, expected, counted): (u64, u32, Counted),
    window: impl Iterator<Item = (u64, Option<i64>)>,
) -> SpotProxy {
    let mut captured = 0;
    let mut sum = Some(0i128);
    let mut last: Option<(u64, i64)> = None;
    for (second, price) in window {
        let Some(price) = price.filter(|price| *price != 0) else {
            continue;
        };
        captured += 1;
        sum = sum.and_then(|sum| sum.checked_add(i128::from(price)));
        if last.is_none_or(|(previous, _)| second > previous) {
            last = Some((second, price));
        }
    }
    let (price, unknown) = match (kind, captured, sum) {
        (_, 0, _) => (None, Some("no_settlement_spot")),
        (ProxyKind::LastSpot, _, _) => (last.map(|(_, price)| price), None),
        (ProxyKind::Mean30Minutes, _, Some(sum)) => {
            let divisor = i128::from(captured);
            let whole = sum / divisor;
            let remainder = sum % divisor;
            let rounded = if remainder.abs() >= (divisor + 1) / 2 {
                whole.checked_add(sum.signum())
            } else {
                Some(whole)
            };
            match rounded.and_then(|price| i64::try_from(price).ok()) {
                Some(price) => (Some(price), None),
                None => (None, Some("settlement_overflow")),
            }
        }
        (ProxyKind::Mean30Minutes, _, None) => (None, Some("settlement_overflow")),
    };
    SpotProxy {
        date,
        close_second: close,
        kind,
        first_second: first,
        last_second: last.map(|(second, _)| second),
        captured,
        expected,
        counted,
        sum_paise: sum.filter(|_| captured > 0),
        price_paise: price,
        unknown,
        source: ProxySource::Chain,
    }
}
