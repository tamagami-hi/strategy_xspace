use super::attribution::Attributed;
use super::holding::{Contract, Holding};
use super::minute_quotes::quoted_of;
use super::minutes::{MinuteDays, minute_dates};
use super::rows::{ATTRIBUTION_FILE, BOOK_FILE, RECORD_FILE};
use crate::archive::chain::columns::{Column, PriceField};
use crate::archive::layout::{MatrixKind, Underlying};
use crate::backtest::input::DAY_BUDGET_BYTES;
use crate::backtest::left_out::left_out_trades;
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::scaled_days::ScaledDays;
use crate::clock::sources::{ChainSource, MatrixSource, Sources};
use crate::exchange::{Exchange, UnderlyingKind};
use crate::results::ResultsError;
use crate::results::daily::DAILY_FILE;
use crate::results::json::{read_json, write_json};
use crate::results::table::{read_table, write_table, write_table_noting};
use crate::results::trades::{TRADES_FILE, Trade};
use crate::results::view::ViewDay;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use time::Date;

const COLUMNS: [Column; 3] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
];

#[derive(Debug, Clone, PartialEq)]
pub struct StoredView {
    pub trades: Vec<Trade>,
    pub days: Vec<ViewDay>,
    pub underlying: String,
    pub kind: UnderlyingKind,
    pub within_a_day: bool,
    pub exchange: Exchange,
    pub share_scales: Vec<ScaledDays>,
}

#[derive(Debug, thiserror::Error)]
pub enum StoredError {
    #[error(transparent)]
    Results(#[from] ResultsError),
    #[error("run.json names the exchange {0}, which is not known")]
    Exchange(String),
    #[error("{NO_KIND}")]
    NoKind,
}

pub const MINUTES_IV: &str = "minutes_iv";
pub const MINUTES_IV_OWN: &str = "own";
pub const TIME_BY: &str = "time_by";
pub const CALENDAR_DAYS: &str = "calendar_days";
pub const NO_KIND: &str = "run.json's strategy document names no underlying type, index or stock, \
    so its trades cannot be told an index's from a stock's";

impl StoredView {
    pub fn read(run: &Path, view: &Path) -> Result<Self, StoredError> {
        let record: RunRecord = read_json(&run.join(RUN_FILE))?;
        let exchange = Exchange::from_name(&record.exchange)
            .ok_or_else(|| StoredError::Exchange(record.exchange.clone()))?;
        let kind = record.underlying_kind().ok_or(StoredError::NoKind)?;
        let left_out = left_out_trades(record.left_out_cycles.as_deref().unwrap_or_default());
        let mut trades: Vec<Trade> = read_table(&run.join(TRADES_FILE))?;
        trades.retain(|trade| !left_out.contains(&trade.trade_id));
        Ok(Self {
            kind,
            within_a_day: record.is_within_a_day(),
            trades,
            days: read_table(&view.join(DAILY_FILE))?,
            underlying: record.underlying,
            exchange,
            share_scales: record.share_scales.unwrap_or_default(),
        })
    }

    pub fn holdings(&self) -> Vec<Holding> {
        let held = self.trades.iter();
        let held = held.filter_map(|trade| Holding::of(trade, self.kind));
        match self.within_a_day {
            true => held.map(Holding::within_a_day).collect(),
            false => held.collect(),
        }
    }

    pub fn holds_an_option(&self) -> bool {
        self.trades.iter().any(|trade| trade.option_type.is_some())
    }

    pub fn minute_days(&self, root: &Path) -> MinuteDays {
        let holdings = self.holdings();
        MinuteDays {
            root: PathBuf::from(root),
            exchange: self.exchange,
            underlying: match self.kind {
                UnderlyingKind::Index => Underlying::from_name(&self.underlying),
                UnderlyingKind::Stock => Underlying::of_tradingsymbol(&self.underlying),
            },
            kind: self.kind,
            options: self.holds_an_option(),
            quoted: quoted_of(&holdings),
            dates: minute_dates(&self.days),
            share_scales: self.share_scales.clone(),
        }
    }

    pub fn sources(&self, archive: &Path) -> Sources {
        let holdings = self.holdings();
        let columns = COLUMNS.to_vec();
        let chain = holdings
            .iter()
            .any(Holding::is_option)
            .then(|| Underlying::from_name(&self.underlying))
            .flatten()
            .map(|underlying| ChainSource {
                underlying,
                columns: columns.clone(),
            });
        let quoted: BTreeSet<(MatrixKind, String)> = holdings
            .iter()
            .filter_map(|holding| match &holding.contract {
                Contract::Quoted { kind, symbol, .. } => Some((*kind, symbol.clone())),
                Contract::Option { .. } => None,
            })
            .collect();
        Sources {
            archive: archive.to_path_buf(),
            chain,
            matrices: quoted
                .into_iter()
                .map(|(kind, symbol)| MatrixSource {
                    kind,
                    symbols: vec![symbol],
                    columns: columns.clone(),
                })
                .collect(),
            day_budget_bytes: DAY_BUDGET_BYTES,
        }
    }
}

pub fn write_attribution(view: &Path, attributed: &Attributed) -> Result<(), ResultsError> {
    let days = attributed.by_the_calendar.iter().map(Date::to_string);
    let days = days.collect::<Vec<String>>().join(",");
    let mut notes = vec![(TIME_BY, attributed.record.time_basis.as_str())];
    if !days.is_empty() {
        notes.push((CALENDAR_DAYS, &days));
    }
    if attributed.reads_minutes {
        notes.push((MINUTES_IV, MINUTES_IV_OWN));
    }
    write_table_noting(&view.join(ATTRIBUTION_FILE), &attributed.rows, &notes)?;
    write_table(&view.join(BOOK_FILE), &attributed.book)?;
    write_json(&view.join(RECORD_FILE), &attributed.record)
}
