use crate::tables::{RiskFreeRateRow, SessionRow, rate_in_force};
use crate::whatif::clock::{LeastDays, Past};
use crate::whatif::days::{Index, TradingDays};
use crate::whatif::held::{Held, NotRead, Tables, days_of};
use crate::whatif::judge::Known;
use crate::whatif::spot::Hours;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use time::Date;

#[derive(Debug)]
pub struct Ground {
    pub(super) index: Index,
    pub(super) chain_days: Vec<Date>,
    pub(super) trading: TradingDays,
    pub(super) sessions: Vec<SessionRow>,
    pub(super) rates: Vec<RiskFreeRateRow>,
    pub(super) past: Arc<Past>,
    pub(super) evenings: Arc<BTreeMap<Date, f64>>,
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

    pub fn anew(&self, candles: &Path, tables: Tables<'_>) -> Result<Self, NotRead> {
        let (calendar, trading) = days_of(candles, self.index, tables.holidays)?;
        let traded = calendar.days.iter().filter(|day| day.chain);
        Ok(Self {
            index: self.index,
            chain_days: traded.map(|day| day.date).collect(),
            trading,
            sessions: tables.sessions.to_vec(),
            rates: tables.rates.to_vec(),
            past: Arc::clone(&self.past),
            evenings: Arc::clone(&self.evenings),
        })
    }

    pub fn index(&self) -> Index {
        self.index
    }

    pub fn chain_days(&self) -> &[Date] {
        &self.chain_days
    }

    pub fn reads(&self, date: Date) -> bool {
        let hours = Hours::of(&self.sessions, self.index, date);
        let rate = rate_in_force(&self.rates, date);
        let trading = self.trading.going_on(date);
        let evening = trading.before(date);
        let evening = evening.filter(|evening| self.trading.holds(*evening));
        let around = hours.is_some() && rate.is_some() && evening.is_some();
        around && trading.holds(date) && self.past.knows(date).is_ok()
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
