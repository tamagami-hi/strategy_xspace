use super::holding::{Contract, Holding, date_of};
use super::leg::Carried;
use super::stored::StoredView;
use crate::clock::unix_second;
use crate::exchange::UnderlyingKind;
use crate::whatif::clock::{Clock, LeastDays};
use crate::whatif::days::Index;
use crate::whatif::ground::Ground;
use crate::whatif::held::{NotRead, Tables};
use std::collections::BTreeMap;
use std::path::Path;
use time::{Date, Time};

const CLOCKED: Index = Index::Nifty;
const READING_THREADS: usize = 2;

#[derive(Debug)]
pub struct MarketTime {
    ground: Ground,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LegClocks {
    begins: u64,
    today: Option<Clock>,
    before: Option<Clock>,
}

impl LegClocks {
    pub fn tells(&self) -> bool {
        self.today.is_some() || self.before.is_some()
    }

    pub fn from(&self, second: u64) -> Option<&Clock> {
        match second < self.begins {
            true => self.before.as_ref(),
            false => self.today.as_ref(),
        }
    }
}

impl MarketTime {
    pub fn of_a_run(
        stored: &StoredView,
        candles: &Path,
        (tables, least): (Tables<'_>, LeastDays),
    ) -> Option<Result<Self, NotRead>> {
        let clocked = stored.kind == UnderlyingKind::Index && stored.underlying == CLOCKED.name();
        (clocked && stored.holds_an_option()).then(|| Self::read(candles, tables, least))
    }

    fn read(candles: &Path, tables: Tables<'_>, least: LeastDays) -> Result<Self, NotRead> {
        let ground = Ground::read(candles, CLOCKED, tables, least, READING_THREADS)?;
        Ok(Self { ground })
    }

    fn clock(&self, date: Date, expiry: Date) -> Option<Clock> {
        let trading = self.ground.trading().going_on(expiry);
        let days = trading.through(date, expiry)?;
        let known = self.ground.known(&trading);
        Clock::for_day(known.past, days, known.index, known.sessions).ok()
    }

    fn leg(&self, date: Date, expiry: Date, carried: Option<&Carried>) -> Option<LegClocks> {
        let ahead = |from: Date| match from < expiry {
            true => self.clock(from, expiry).map(Some),
            false => Some(None),
        };
        let before = carried.and_then(|carried| carried.read);
        let before = before.and_then(|read| date_of(read.second));
        Some(LegClocks {
            begins: unix_second(date, Time::MIDNIGHT),
            today: ahead(date)?,
            before: before.map_or(Some(None), ahead)?,
        })
    }

    pub fn of_the_legs(
        &self,
        date: Date,
        held: &[&Holding],
        carried: &BTreeMap<u32, Carried>,
    ) -> Option<BTreeMap<u32, LegClocks>> {
        let options = held.iter().filter_map(|holding| match holding.contract {
            Contract::Option { expiry, .. } => Some((holding.trade, expiry)),
            Contract::Quoted { .. } => None,
        });
        options
            .map(|(trade, expiry)| Some((trade, self.leg(date, expiry, carried.get(&trade))?)))
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/exposure/market_time.rs"]
mod tests;
