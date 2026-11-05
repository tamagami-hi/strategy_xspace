use super::{Row, day_rows, unread_day};
use crate::archive::chain::columns::{Column, PriceField};
use crate::archive::layout::Underlying;
use crate::backtest::input::DAY_BUDGET_BYTES;
use crate::clock::ClockError;
use crate::clock::sources::{ChainSource, SourceDays, Sources};
use crate::exchange::{UnderlyingKind, exchange_of};
use crate::exposure::rows::RateRead;
use crate::exposure::step::ViewPart;
use crate::exposure::walk::DayPart;
use crate::results::ResultsError;
use crate::results::json::write_json;
use crate::results::table::write_table;
use crate::results::view::ViewDay;
use crate::smile::Reason;
use crate::smile::table::SMILE_FILE;
use crate::tables::{RiskFreeRateRow, SessionRow};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use time::Date;

pub const RECORD_FILE: &str = "smile.json";

const QUOTES: [Column; 2] = [
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
];

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SmileRecord {
    pub view: String,
    pub has_chain: bool,
    pub days_kept: u32,
    pub risk_free_rates: Vec<RateRead>,
    pub ssp_core_version: String,
}

pub struct Given<'a> {
    pub view: &'a str,
    pub underlying: &'a str,
    pub days: &'a [ViewDay],
    pub rates: &'a [RiskFreeRateRow],
    pub sessions: &'a [SessionRow],
}

pub struct SmileDays<'a> {
    given: Given<'a>,
    rows: Vec<Row>,
}

fn has_chain(underlying: &str) -> bool {
    exchange_of(UnderlyingKind::Index, underlying).is_some()
}

pub fn sources(underlying: &str, archive: &Path) -> Sources {
    let chain = Underlying::from_name(underlying)
        .filter(|_| has_chain(underlying))
        .map(|underlying| ChainSource {
            underlying,
            columns: QUOTES.to_vec(),
        });
    Sources {
        archive: archive.to_path_buf(),
        chain,
        matrices: Vec::new(),
        day_budget_bytes: DAY_BUDGET_BYTES,
    }
}

impl<'a> SmileDays<'a> {
    pub fn new(given: Given<'a>) -> Self {
        Self {
            given,
            rows: Vec::new(),
        }
    }

    fn kept(&self) -> impl Iterator<Item = &ViewDay> {
        let days = self.given.days.iter();
        days.filter(|day| day.kept && !day.day.status.is_gap())
    }

    fn entry_of(&self, date: Date) -> Option<i64> {
        let found = self.kept().find(|day| day.day.date == date);
        found.and_then(|day| day.day.first_entry_ts)
    }

    fn record(&self) -> SmileRecord {
        let read: BTreeSet<i64> = self
            .rows
            .iter()
            .filter_map(|row| row.risk_free_rate_id)
            .collect();
        let rates = self.given.rates.iter();
        SmileRecord {
            view: self.given.view.to_string(),
            has_chain: has_chain(self.given.underlying),
            days_kept: self.kept().count() as u32,
            risk_free_rates: rates
                .filter(|row| read.contains(&row.id))
                .map(RateRead::from)
                .collect(),
            ssp_core_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

impl ViewPart for SmileDays<'_> {
    fn dates(&self) -> Vec<Date> {
        match has_chain(self.given.underlying) {
            true => self.kept().map(|day| day.day.date).collect(),
            false => Vec::new(),
        }
    }

    fn write(self, view: &Path) -> Result<(), ResultsError> {
        write_table(&view.join(SMILE_FILE), &self.rows)?;
        write_json(&view.join(RECORD_FILE), &self.record())
    }
}

impl DayPart for SmileDays<'_> {
    fn read_day(&mut self, day: &Arc<SourceDays>) {
        let entry = self.entry_of(day.date());
        let rows = day_rows(day, entry, self.given.rates, self.given.sessions);
        self.rows.extend(rows);
    }

    fn not_opened(&mut self, date: Date, _error: &ClockError) {
        let rows = unread_day(date, self.entry_of(date), Reason::NoMarketData);
        self.rows.extend(rows);
    }
}
