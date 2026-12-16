use crate::auth::login::unix_ms;
use crate::db::{source_days, tables};
use sqlx::PgPool;
use ssp_core::archive::layout::{INDICES, Underlying};
use ssp_core::calendar::days::{IndexDay, index_days, trading_dates};
use ssp_core::candles::names::Timeframe;
use ssp_core::catalogue::build::{Inputs, Query, build_catalogue};
use ssp_core::catalogue::candles::{CandleInputs, candle_catalogue, stock_candle_catalogue};
use ssp_core::catalogue::object::Catalogue;
use ssp_core::registry::log::{LOG_FILE, read_log};
use ssp_core::registry::table::Registry;
use ssp_core::scan::ScanIndex;
use ssp_core::spec::document::Underlying as Traded;
use ssp_core::tables::{ChargeRow, LotSizeRow, SessionRow};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, PoisonError, RwLock};
use time::OffsetDateTime;

#[derive(Debug, Clone)]
pub struct Sources {
    pub archive: PathBuf,
    pub registry: PathBuf,
}

struct Read {
    days: Vec<IndexDay>,
    registry: Arc<Registry>,
    scans: Arc<ScanIndex>,
    lot_sizes: Vec<LotSizeRow>,
    charges: Vec<ChargeRow>,
    sessions: Vec<SessionRow>,
    built_ts: u64,
}

#[derive(Default)]
pub struct Catalogues {
    current: RwLock<Option<Arc<Read>>>,
    rebuilding: tokio::sync::Mutex<()>,
}

fn read_sources(archive: &Path, registry: &Path) -> anyhow::Result<(Vec<IndexDay>, Registry)> {
    let days = if archive.join(INDICES).is_dir() {
        index_days(archive)?
    } else {
        Vec::new()
    };
    let registry = match std::fs::read(registry.join(LOG_FILE)) {
        Ok(bytes) => read_log(&bytes).registry,
        Err(error) if error.kind() == ErrorKind::NotFound => Registry::default(),
        Err(error) => return Err(error.into()),
    };
    Ok((days, registry))
}

pub fn on_candle_files(
    inputs: &CandleInputs<'_>,
    traded: &Traded,
    query: &Query,
    as_of_ts: u64,
) -> Result<Catalogue, String> {
    match traded {
        Traded::Stock { symbol } => Ok(stock_candle_catalogue(inputs, symbol, query, as_of_ts)),
        Traded::Index { name } => {
            let underlying = Underlying::from_name(name)
                .ok_or_else(|| format!("{name} is not an underlying's name"))?;
            Ok(candle_catalogue(inputs, underlying, query, as_of_ts))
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
        let (archive, registry) = (sources.archive.clone(), sources.registry.clone());
        let (days, registry) =
            tokio::task::spawn_blocking(move || read_sources(&archive, &registry)).await??;
        let read = Read {
            days,
            registry: Arc::new(registry),
            scans: Arc::new(source_days::index(pool).await?),
            lot_sizes: tables::lot_sizes(pool).await?,
            charges: tables::charges(pool).await?,
            sessions: tables::sessions(pool).await?,
            built_ts: unix_ms(now).max(0) as u64,
        };
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(read));
        Ok(())
    }

    pub fn archive_days(&self) -> Option<usize> {
        let read = self
            .current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?;
        Some(trading_dates(&read.days).len())
    }

    pub fn registry(&self) -> Option<Arc<Registry>> {
        let read = self
            .current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?;
        Some(Arc::clone(&read.registry))
    }

    pub fn scans(&self) -> Option<Arc<ScanIndex>> {
        let read = self
            .current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?;
        Some(Arc::clone(&read.scans))
    }

    pub fn answer(&self, query: &Query) -> Option<Catalogue> {
        let read = self
            .current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?;
        let inputs = Inputs {
            days: &read.days,
            registry: &read.registry,
            lot_sizes: &read.lot_sizes,
            charges: &read.charges,
            sessions: &read.sessions,
        };
        Some(build_catalogue(&inputs, query, read.built_ts))
    }

    pub fn on_candles(
        &self,
        (root, timeframe): (&Path, Timeframe),
        traded: &Traded,
        query: &Query,
    ) -> Option<Result<Catalogue, String>> {
        let read = self
            .current
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()?;
        let inputs = CandleInputs {
            root,
            timeframe,
            lot_sizes: &read.lot_sizes,
            charges: &read.charges,
            sessions: &read.sessions,
        };
        Some(on_candle_files(&inputs, traded, query, read.built_ts))
    }
}
