use crate::tables::{RiskFreeRateRow, SessionRow};
use crate::whatif::clock::{LeastDays, Past};
use crate::whatif::days::{Index, TradingDays};
use crate::whatif::held::{Held, NotRead, Tables};
use crate::whatif::judge::Known;
use std::collections::BTreeMap;
use std::path::Path;
use time::Date;

#[derive(Debug)]
pub struct Ground {
    pub(super) index: Index,
    pub(super) trading: TradingDays,
    pub(super) sessions: Vec<SessionRow>,
    pub(super) rates: Vec<RiskFreeRateRow>,
    pub(super) past: Past,
    pub(super) evenings: BTreeMap<Date, f64>,
}

impl Ground {
    pub fn read(
        candles: &Path,
        index: Index,
        tables: Tables<'_>,
        least: LeastDays,
        threads: usize,
    ) -> Result<Self, NotRead> {
        let held = Held::read(candles.to_path_buf(), index, tables, least, threads)?;
        Ok(held.into_ground())
    }

    pub fn index(&self) -> Index {
        self.index
    }

    pub fn trading(&self) -> &TradingDays {
        &self.trading
    }

    pub fn sessions(&self) -> &[SessionRow] {
        &self.sessions
    }

    pub fn known<'a>(&'a self, trading: &'a TradingDays) -> Known<'a> {
        Known {
            index: self.index,
            trading,
            sessions: &self.sessions,
            rates: &self.rates,
            past: &self.past,
            evenings: &self.evenings,
        }
    }
}
