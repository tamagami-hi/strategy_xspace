use crate::auth::login::unix_ms;
use crate::catalogue::on_candle_files;
use crate::db::runs::RunRow;
use crate::http::chain_expiries::ChainExpiries;
use crate::jobs::builder::Builder;
use crate::jobs::builder_tables::Tables;
use crate::run_candles::RunCandles;
use ssp_core::backtest::input::{AdminRows, Progress, RunFields};
use ssp_core::backtest::matrix::name;
use ssp_core::backtest::not_run::{Folders, NotRun, days_not_run};
use ssp_core::backtest::{self, Accepted, Extras, HybridRun, RunError, RunInput, RunSummary};
use ssp_core::catalogue::build::Query;
use ssp_core::catalogue::candles::{CandleInputs, ChainExpiry};
use ssp_core::catalogue::object::Catalogue;
use ssp_core::results::view::StrategyVersion;
use ssp_core::spec::document::Document;
use ssp_core::spec::series::DataMode;
use ssp_core::store::day_source::StoreAccess;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

pub const NO_CANDLE_ROOT: &str =
    "an ohlc or a hybrid run reads the candle files, and SSP_CANDLES_DIR is unset";

pub(crate) struct OnArchive {
    pub(crate) catalogue: Catalogue,
    pub(crate) store: Option<StoreAccess>,
}

pub(crate) enum Source {
    Archive(Box<OnArchive>),
    Candles {
        root: PathBuf,
        candles: RunCandles,
        as_of_ts: u64,
    },
    Hybrid {
        archive: Box<OnArchive>,
        root: PathBuf,
        candles: RunCandles,
        as_of_ts: u64,
    },
}

pub(crate) struct Work {
    pub(crate) document: Document,
    pub(crate) strategy: StrategyVersion,
    pub(crate) fields: RunFields,
    pub(crate) tables: Tables,
    pub(crate) source: Source,
    pub(crate) archive: PathBuf,
    pub(crate) candle_files: Option<PathBuf>,
    pub(crate) accepted: Accepted,
    pub(crate) folder: PathBuf,
    pub(crate) dhan: PathBuf,
    pub(crate) expiries: Arc<ChainExpiries>,
}

impl Builder {
    pub(crate) fn on_candles(
        &self,
        run: &RunRow,
        fields: &RunFields,
    ) -> Result<Option<Source>, String> {
        if fields.data_mode != DataMode::Ohlc {
            return Ok(None);
        }
        let (root, candles, as_of_ts) = self.candle_files(run)?;
        Ok(Some(Source::Candles {
            root,
            candles,
            as_of_ts,
        }))
    }

    pub(crate) fn hybrid(&self, run: &RunRow, archive: OnArchive) -> Result<Source, String> {
        let (root, candles, as_of_ts) = self.candle_files(run)?;
        Ok(Source::Hybrid {
            archive: Box::new(archive),
            root,
            candles,
            as_of_ts,
        })
    }

    pub(crate) fn candle_files(&self, run: &RunRow) -> Result<(PathBuf, RunCandles, u64), String> {
        let root = self.candles.clone().ok_or(NO_CANDLE_ROOT)?;
        let stored = run.candles.as_ref().ok_or("the run stores no candles")?;
        let candles = RunCandles::parse_stored(&stored.0).map_err(|refused| {
            let members: Vec<&str> = refused.iter().map(|refusal| refusal.member).collect();
            format!("the run's candles are refused at {}", members.join(", "))
        })?;
        Ok((root, candles, unix_ms(self.clock.now()).max(0) as u64))
    }
}

impl Work {
    pub(crate) fn run(
        &self,
        progress: &mut dyn FnMut(&Progress),
        stop: &AtomicBool,
    ) -> Result<RunSummary, RunError> {
        let tables = &self.tables;
        let extras = Extras {
            accepted: self.accepted,
            risk_free_rates: &tables.risk_free_rates,
            market_rows: &tables.market_rows,
            minute_rows: &tables.minute_rows,
            ..Extras::default()
        };
        let (candle_catalogue, on_archive);
        let (catalogue, store) = match &self.source {
            Source::Archive(on) | Source::Hybrid { archive: on, .. } => {
                on_archive = on.catalogue.clone().with_splits(&tables.splits);
                (&on_archive, on.store.as_ref())
            }
            Source::Candles { root, as_of_ts, .. } => {
                candle_catalogue = self.candle_catalogue(root, *as_of_ts)?;
                (&candle_catalogue, None)
            }
        };
        let input = RunInput {
            document: &self.document,
            strategy: &self.strategy,
            fields: self.fields,
            brokerage: tables.plan(name(&self.document)),
            archive: &self.archive,
            tables: AdminRows {
                sessions: &tables.sessions,
                lot_sizes: &tables.lot_sizes,
                charges: &tables.charges,
                holidays: &tables.holidays,
                ticks: &tables.ticks,
            },
            catalogue,
            folder: &self.folder,
            store,
        };
        match &self.source {
            Source::Archive(_) => backtest::run_with(&input, &extras, progress, stop),
            Source::Candles { root, candles, .. } => backtest::run_on_candles(
                &input,
                &candles.on(root, Some(&self.dhan)),
                &extras,
                progress,
                stop,
            ),
            Source::Hybrid {
                root,
                candles,
                as_of_ts,
                ..
            } => {
                let candle_catalogue = self.candle_catalogue(root, *as_of_ts)?;
                let hybrid = HybridRun {
                    candles: candles.on(root, Some(&self.dhan)),
                    candle_catalogue: &candle_catalogue,
                    prefer: candles.first(),
                };
                backtest::run_hybrid(&input, &hybrid, &extras, progress, stop)
            }
        }
    }

    pub(crate) fn days_not_run(&self) -> Vec<NotRun> {
        let folders = Folders {
            archive: &self.archive,
            candles: self.candle_files.as_deref(),
        };
        days_not_run(&self.document, &self.fields, folders)
    }

    fn candle_catalogue(&self, root: &Path, as_of_ts: u64) -> Result<Catalogue, RunError> {
        let on = OnCandles {
            root,
            as_of_ts,
            expiries: self.expiries.as_ref(),
        };
        candle_catalogue_of(&self.tables, &self.fields, &self.document, on)
            .map_err(RunError::Unsupported)
    }
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct OnCandles<'a> {
    pub(crate) root: &'a Path,
    pub(crate) as_of_ts: u64,
    pub(crate) expiries: &'a dyn ChainExpiry,
}

pub(crate) fn candle_catalogue_of(
    tables: &Tables,
    fields: &RunFields,
    document: &Document,
    on: OnCandles<'_>,
) -> Result<Catalogue, String> {
    let query = Query {
        from: Some(fields.date_from),
        to: Some(fields.date_to),
        include_untrusted_days: fields.include_untrusted_days,
    };
    let timeframe =
        backtest::candle_timeframe(fields.bar_timeframe).map_err(|refused| refused.to_string())?;
    let inputs = CandleInputs {
        root: on.root,
        timeframe,
        lot_sizes: &tables.lot_sizes,
        charges: &tables.charges,
        sessions: &tables.sessions,
        expiries: on.expiries,
    };
    let catalogue = on_candle_files(&inputs, &document.underlying, &query, on.as_of_ts)?;
    Ok(catalogue.with_splits(&tables.splits))
}
