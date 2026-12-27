use crate::archive::chain::columns::Side;
use crate::candles::replay_day::CandleReplayDay;
use crate::whatif::judging::Start;
use crate::whatif::mark::{MOST_TIMES, Mark, counts};
use crate::whatif::played::PlayedDay;
use crate::whatif::ranges::ALL_DAYS;
use crate::whatif::seen::AShare;
use crate::whatif::spot::MINUTE;
use time::Date;

pub const PIN_START: usize = 285;
pub const PINNED: &str = "expiry days that settle at the strike with the most open interest";
const NEAR: f64 = 0.002;
const PAISE: f64 = 100.0;

#[derive(Debug, Clone, PartialEq)]
pub struct PinSeen {
    pub date: Date,
    pub strike: f64,
    pub near: AShare,
}

fn most_held(strikes: &[i64], held: impl Fn(Side, usize) -> Option<u64>) -> Option<f64> {
    let both = |place: usize| {
        let each = [Side::Call, Side::Put].into_iter();
        each.filter_map(|side| held(side, place)).sum::<u64>()
    };
    let strikes = strikes.iter().enumerate();
    let most = strikes.map(|(place, strike)| (both(place), *strike));
    let (held, strike) = most.max_by_key(|(held, strike)| (*held, std::cmp::Reverse(*strike)))?;
    (held > 0).then_some(strike as f64 / PAISE)
}

pub fn most_open_interest(day: &CandleReplayDay, second: u64) -> Option<f64> {
    let frame = day.closed_by(second)?;
    let held = |side: Side, place: usize| day.leg(frame, side, place)?.oi();
    most_held(day.strikes(), held)
}

pub fn pin_seen<D: PlayedDay>(start: &Start<'_, D>, strike: f64) -> Option<PinSeen> {
    let (from, to) = start.behind.averaged()?;
    let second = start.known.second();
    let minutes = (from + MINUTE..=to).step_by(MINUTE as usize);
    let minutes = minutes.map(|ends| ((ends - second) / MINUTE) as usize);
    let minutes: Vec<usize> = minutes.collect();
    let is_near = |levels: &dyn Fn(usize) -> f64| {
        let mean = minutes.iter().map(|minute| levels(*minute)).sum::<f64>() / minutes.len() as f64;
        (mean / strike - 1.0).abs() <= NEAR
    };
    let (real, spots) = (start.way.column(), start.paths.spots());
    let known = minutes.iter().all(|minute| !real.at(*minute)[0].is_nan());
    let near = (0..spots.paths())
        .filter(|path| is_near(&|minute| f64::from(spots.at(minute)[*path])))
        .count();
    known.then(|| PinSeen {
        date: start.known.date(),
        strike,
        near: AShare {
            real: is_near(&|minute| f64::from(real.at(minute)[0])),
            paths: near as f64 / spots.paths() as f64,
        },
    })
}

pub fn pin_mark(seen: &[PinSeen]) -> Mark {
    let shares: Vec<f64> = seen.iter().map(|day| day.near.paths).collect();
    let count = seen.iter().filter(|day| day.near.real).count() as f64;
    let named = ("B9", PINNED, ALL_DAYS);
    Mark::by_luck(named, (seen.len(), count), MOST_TIMES, |level| {
        counts(&shares, level)
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/pin.rs"]
mod tests;
