use crate::auth::login::unix_ms;
use crate::db::{source_days, stock_splits, tables};
use sqlx::PgPool;
use ssp_core::archive::layout::{INDICES, Underlying};
use ssp_core::backtest::session::exchange;
use ssp_core::backtest::stood_in::own_rows_from;
use ssp_core::calendar::days::{IndexDay, index_days, trading_dates};
use ssp_core::candles::calendar::{StockDerivativeDays, chain_underlyings, stock_derivative_days};
use ssp_core::candles::names::Timeframe;
use ssp_core::catalogue::build::{Inputs, Query, build_catalogue};
use ssp_core::catalogue::candles::{
    CandleInputs, ChainExpiry, candle_catalogue, stock_candle_catalogue,
};
use ssp_core::catalogue::matrix::MatrixDays;
use ssp_core::catalogue::object::Catalogue;
use ssp_core::exchange::INDIA_VIX;
use ssp_core::feed::instruments::Listed;
use ssp_core::scan::{ScanIndex, Scanned};
use ssp_core::spec::document::{Document, Underlying as Traded};
use ssp_core::splits::StockSplit;
use ssp_core::tables::{ChargeRow, LotSizeRow, SessionRow};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};
use time::{Date, OffsetDateTime};

#[derive(Debug, Clone)]
pub struct Sources {
    pub archive: PathBuf,
    pub candles: Option<PathBuf>,
}

struct Read {
    days: Vec<IndexDay>,
    scans: Arc<ScanIndex>,
    matrix: MatrixDays,
    held: BTreeSet<String>,
    lot_sizes: Vec<LotSizeRow>,
    charges: Vec<ChargeRow>,
    sessions: Vec<SessionRow>,
    splits: Vec<StockSplit>,
    derivatives: Arc<StockDerivatives>,
    built_ts: u64,
}

pub type StockDerivatives = BTreeMap<String, StockDerivativeDays>;

pub struct Listing(Arc<Read>);

impl Listing {
    pub fn listed(&self) -> Listed<'_> {
        Listed {
            days: &self.0.days,
            scans: &self.0.scans,
        }
    }

    pub fn matrix(&self) -> &MatrixDays {
        &self.0.matrix
    }
}

#[derive(Default)]
pub struct Catalogues {
    current: RwLock<Option<Arc<Read>>>,
    rebuilding: tokio::sync::Mutex<()>,
}

type Found = (Vec<IndexDay>, Vec<String>, StockDerivatives);

fn read_sources(sources: &Sources, stocks: &BTreeSet<String>) -> anyhow::Result<Found> {
    let archive = &sources.archive;
    let days = if archive.join(INDICES).is_dir() {
        index_days(archive)?
    } else {
        Vec::new()
    };
    let Some(candles) = sources.candles.as_deref() else {
        return Ok((days, Vec::new(), StockDerivatives::new()));
    };
    Ok((
        days,
        chain_underlyings(candles),
        derivatives(candles, stocks),
    ))
}

fn derivatives(root: &Path, stocks: &BTreeSet<String>) -> StockDerivatives {
    let walked = stocks
        .iter()
        .filter_map(|name| Some((name.clone(), stock_derivative_days(root, name).ok()?)));
    walked
        .filter(|(_, days)| !days.chain.is_empty() || !days.futures.is_empty())
        .collect()
}

fn held_by(scanned: &Scanned, equities: BTreeSet<String>, chains: Vec<String>) -> BTreeSet<String> {
    let indices = scanned
        .index
        .accepted_chains()
        .into_iter()
        .map(str::to_string);
    let mut held: BTreeSet<String> = indices.chain(scanned.matrix.names()).collect();
    held.extend(equities);
    held.extend(chains);
    held.remove(INDIA_VIX);
    held
}

pub fn on_candle_files(
    inputs: &CandleInputs<'_>,
    traded: &Traded,
    query: &Query,
    as_of_ts: u64,
) -> Result<Catalogue, String> {
    let catalogue = match traded {
        Traded::Stock { symbol } => stock_candle_catalogue(inputs, symbol, query, as_of_ts),
        Traded::Index { name } => {
            let underlying = Underlying::from_name(name)
                .ok_or_else(|| format!("{name} is not an underlying's name"))?;
            candle_catalogue(inputs, underlying, query, as_of_ts)
        }
    };
    inputs.expiries.keep();
    Ok(catalogue)
}

impl Read {
    fn on_candles<'a>(
        &'a self,
        (root, timeframe): (&'a Path, Timeframe),
        expiries: &'a dyn ChainExpiry,
    ) -> CandleInputs<'a> {
        CandleInputs {
            root,
            timeframe,
            lot_sizes: &self.lot_sizes,
            charges: &self.charges,
            sessions: &self.sessions,
            expiries,
        }
    }
}

impl Catalogues {
    pub async fn rebuild(
        &self,
        pool: &PgPool,
        sources: &Sources,
        now: OffsetDateTime,
    ) -> anyhow::Result<()> {
        let _turn = self.rebuilding.lock().await;
        let equities = source_days::every_equity_stock(pool).await?;
        let (listed, stocks) = (sources.clone(), equities.clone());
        let read = move || read_sources(&listed, &stocks);
        let (days, chains, derivatives) = tokio::task::spawn_blocking(read).await??;
        let scanned = source_days::scanned(pool).await?;
        let held = held_by(&scanned, equities, chains);
        let read = Read {
            days,
            scans: Arc::new(scanned.index),
            matrix: scanned.matrix,
            held,
            lot_sizes: tables::lot_sizes(pool).await?,
            charges: tables::charges(pool).await?,
            sessions: tables::sessions(pool).await?,
            splits: stock_splits::rows(pool).await?,
            derivatives: Arc::new(derivatives),
            built_ts: unix_ms(now).max(0) as u64,
        };
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(read));
        Ok(())
    }

    fn read(&self) -> Option<Arc<Read>> {
        self.current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn archive_days(&self) -> Option<usize> {
        let read = self.read()?;
        Some(trading_dates(&read.days).len())
    }

    pub fn listing(&self) -> Option<Listing> {
        self.read().map(Listing)
    }

    pub fn scans(&self) -> Option<Arc<ScanIndex>> {
        let read = self.read()?;
        Some(Arc::clone(&read.scans))
    }

    pub fn stock_derivatives(&self) -> Option<Arc<StockDerivatives>> {
        let read = self.read()?;
        Some(Arc::clone(&read.derivatives))
    }

    pub fn held_underlyings(&self) -> Option<BTreeSet<String>> {
        let read = self.read()?;
        (!read.held.is_empty()).then(|| read.held.clone())
    }

    pub fn answer(&self, query: &Query) -> Option<Catalogue> {
        let read = self.read()?;
        let inputs = Inputs {
            days: &read.days,
            scans: &read.scans,
            matrix: &read.matrix,
            lot_sizes: &read.lot_sizes,
            charges: &read.charges,
            sessions: &read.sessions,
        };
        let catalogue = build_catalogue(&inputs, query, read.built_ts);
        Some(catalogue.with_splits(&read.splits))
    }

    pub fn own_rows_from(&self, document: &Document) -> Option<Date> {
        let read = self.read()?;
        let exchange = exchange(document).ok()?;
        own_rows_from(document, exchange, (&read.lot_sizes, &read.charges))
    }

    pub fn on_candles(
        &self,
        at: (&Path, Timeframe),
        traded: &Traded,
        (query, expiries): (&Query, &dyn ChainExpiry),
    ) -> Option<Result<Catalogue, String>> {
        let read = self.read()?;
        let inputs = read.on_candles(at, expiries);
        let catalogue = on_candle_files(&inputs, traded, query, read.built_ts);
        Some(catalogue.map(|catalogue| catalogue.with_splits(&read.splits)))
    }

    pub fn judged<T>(
        &self,
        at: (&Path, Timeframe),
        expiries: &dyn ChainExpiry,
        judge: impl FnOnce(&CandleInputs<'_>) -> T,
    ) -> Option<T> {
        let read = self.read()?;
        Some(judge(&read.on_candles(at, expiries)))
    }
}
