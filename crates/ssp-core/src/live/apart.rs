use crate::costs::ticks::OPTION_TICK_PAISE;
use crate::live::minute::Minute;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

const FIVE: i64 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PriceOf {
    Index,
    IndiaVix,
    Call,
    Put,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Largest {
    pub of: PriceOf,
    pub strike_paise: Option<i64>,
    pub minute_ts: u64,
    pub live_x100: i64,
    pub archive_x100: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Apart {
    pub same: usize,
    pub within_one_tick: usize,
    pub within_five_ticks: usize,
    pub beyond: usize,
    pub on_one_side_only: usize,
    pub largest: Option<Largest>,
}

type Named = (PriceOf, Option<i64>);

fn price(minute: &Minute, (of, strike): Named) -> Option<i64> {
    let listed = strike.and_then(|strike| minute.strikes.binary_search(&strike).ok());
    match of {
        PriceOf::Index => minute.index,
        PriceOf::IndiaVix => minute.vix,
        PriceOf::Call => minute.calls[listed?],
        PriceOf::Put => minute.puts[listed?],
    }
}

fn milliseconds(second: u64) -> u64 {
    second * 1_000
}

impl Apart {
    pub fn add(&mut self, used: &Minute, archived: &Minute) {
        let strikes: BTreeSet<i64> = used
            .strikes
            .iter()
            .chain(&*archived.strikes)
            .copied()
            .collect();
        let options = strikes.into_iter().map(Some);
        let options = options.flat_map(|strike| [(PriceOf::Call, strike), (PriceOf::Put, strike)]);
        let named = [(PriceOf::Index, None), (PriceOf::IndiaVix, None)];
        for of in named.into_iter().chain(options) {
            match (price(used, of), price(archived, of)) {
                (Some(live), Some(archive)) => self.held_against(used.ends, of, (live, archive)),
                (None, None) => {}
                _ => self.on_one_side_only += 1,
            }
        }
    }

    fn held_against(&mut self, ends: u64, (of, strike): Named, (live, archive): (i64, i64)) {
        let apart = (live - archive).abs();
        let counted = match apart {
            0 => &mut self.same,
            apart if apart <= OPTION_TICK_PAISE => &mut self.within_one_tick,
            apart if apart <= FIVE * OPTION_TICK_PAISE => &mut self.within_five_ticks,
            _ => &mut self.beyond,
        };
        *counted += 1;
        let largest = self.largest;
        let largest = largest.map_or(0, |held| (held.live_x100 - held.archive_x100).abs());
        if apart > largest {
            self.largest = Some(Largest {
                of,
                strike_paise: strike,
                minute_ts: milliseconds(ends),
                live_x100: live,
                archive_x100: archive,
            });
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/apart.rs"]
mod tests;
