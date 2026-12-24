use crate::db::runs::RunRow;
use crate::db::settings;
use crate::jobs::builder::{Builder, Tables, text};
use crate::jobs::builder_work::{OnArchive, OnCandles, Source, candle_catalogue_of};
use crate::jobs::lot_refresh::KEPT_FOLDER;
use crate::run_candles::RunCandles;
use sqlx::PgPool;
use ssp_core::backtest::HybridRun;
use ssp_core::backtest::candle_trials::{run_trials_hybrid, run_trials_on_candles};
use ssp_core::backtest::input::RunFields;
use ssp_core::backtest::trials::{Trial, TrialProgress, run_trials};
use ssp_core::backtest::{Extras, RunError, RunInput, RunSummary};
use ssp_core::catalogue::object::Catalogue;
use ssp_core::spec::document::Document;
use ssp_core::spec::series::DataMode;
use ssp_core::store::day_source::StoreAccess;
use std::num::NonZeroUsize;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

pub(crate) const SECONDS_THREADS: usize = 2;
pub(crate) const CANDLE_THREADS: usize = 1;

enum Walked {
    Seconds,
    Candles(PathBuf, RunCandles),
    Hybrid(PathBuf, RunCandles, Box<Catalogue>),
}

pub(crate) struct TrialSource {
    pub(crate) catalogue: Catalogue,
    pub(crate) store: Option<StoreAccess>,
    walked: Walked,
    dhan: PathBuf,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Threads {
    pub(crate) seconds: usize,
    pub(crate) candles: usize,
}

impl Threads {
    pub(crate) fn of(seconds: Option<i64>, candles: Option<i64>, cores: usize) -> Self {
        let one = |set: Option<i64>, unset: usize| {
            let asked = set.and_then(|count| usize::try_from(count).ok());
            asked.unwrap_or(unset).clamp(1, cores.max(1))
        };
        Self {
            seconds: one(seconds, SECONDS_THREADS),
            candles: one(candles, CANDLE_THREADS),
        }
    }

    pub(crate) async fn read(pool: &PgPool) -> Result<Self, String> {
        let seconds = settings::count(pool, settings::SWEEP_THREADS_SECONDS);
        let seconds = seconds.await.map_err(text)?;
        let candles = settings::count(pool, settings::SWEEP_THREADS_CANDLES);
        let candles = candles.await.map_err(text)?;
        let cores = std::thread::available_parallelism().map_or(1, NonZeroUsize::get);
        Ok(Self::of(seconds, candles, cores))
    }
}

pub(crate) struct Waved<'a> {
    pub(crate) trials: &'a [Trial<'a>],
    pub(crate) threads: Threads,
    pub(crate) progress: &'a mut dyn FnMut(&TrialProgress),
    pub(crate) done: &'a mut dyn FnMut(usize, &RunSummary),
    pub(crate) stop: &'a AtomicBool,
}

impl Builder {
    pub(crate) fn trial_source(
        &self,
        run: &RunRow,
        fields: &RunFields,
        document: &Document,
        tables: &Tables,
    ) -> Result<TrialSource, String> {
        let dhan = self.app_data.join(KEPT_FOLDER);
        if let Some(Source::Candles {
            root,
            candles,
            as_of_ts,
        }) = self.on_candles(run, fields)?
        {
            let on = OnCandles {
                root: &root,
                as_of_ts,
                expiries: self.chain_expiries.as_ref(),
            };
            return Ok(TrialSource {
                catalogue: candle_catalogue_of(tables, fields, document, on)?,
                store: None,
                walked: Walked::Candles(root, candles),
                dhan,
            });
        }
        let OnArchive { catalogue, store } = self.on_archive(fields)?;
        let walked = match fields.data_mode {
            DataMode::Hybrid => {
                let (root, candles, as_of_ts) = self.candle_files(run)?;
                let on = OnCandles {
                    root: &root,
                    as_of_ts,
                    expiries: self.chain_expiries.as_ref(),
                };
                let on_candles = candle_catalogue_of(tables, fields, document, on)?;
                Walked::Hybrid(root, candles, Box::new(on_candles))
            }
            DataMode::PerSecond | DataMode::Ohlc => Walked::Seconds,
        };
        Ok(TrialSource {
            catalogue: catalogue.with_splits(&tables.splits),
            store,
            walked,
            dhan,
        })
    }
}

impl TrialSource {
    pub(crate) fn run(
        &self,
        input: &RunInput<'_>,
        extras: &Extras<'_>,
        waved: Waved<'_>,
    ) -> Result<(), RunError> {
        let Waved {
            trials,
            threads,
            progress,
            done,
            stop,
        } = waved;
        match &self.walked {
            Walked::Candles(root, candles) => {
                let on = candles.on(root, Some(&self.dhan));
                let told = (progress, done);
                run_trials_on_candles(input, &on, extras, trials, threads.candles, told, stop)
            }
            Walked::Hybrid(root, candles, on_candles) => {
                let hybrid = HybridRun {
                    candles: candles.on(root, Some(&self.dhan)),
                    candle_catalogue: on_candles,
                    prefer: candles.first(),
                };
                let told = (progress, done);
                run_trials_hybrid(input, &hybrid, extras, trials, threads.candles, told, stop)
            }
            Walked::Seconds => {
                run_trials(input, extras, trials, threads.seconds, progress, done, stop)
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/jobs/sweep_source.rs"]
mod tests;
