use crate::db::runs::RunRow;
use crate::jobs::builder::{Builder, Tables};
use crate::jobs::builder_work::{OnArchive, OnCandles, Source, candle_catalogue_of};
use crate::jobs::lot_refresh::KEPT_FOLDER;
use crate::run_candles::RunCandles;
use ssp_core::backtest::HybridRun;
use ssp_core::backtest::candle_trials::{run_trials_hybrid, run_trials_on_candles};
use ssp_core::backtest::input::RunFields;
use ssp_core::backtest::trials::{Trial, TrialProgress, run_trials};
use ssp_core::backtest::{Extras, RunError, RunInput, RunSummary};
use ssp_core::catalogue::object::Catalogue;
use ssp_core::registry::table::Registry;
use ssp_core::spec::document::Document;
use ssp_core::spec::series::DataMode;
use ssp_core::store::day_source::StoreAccess;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

enum Walked {
    Seconds,
    Candles(PathBuf, RunCandles),
    Hybrid(PathBuf, RunCandles, Box<Catalogue>),
}

pub(crate) struct TrialSource {
    pub(crate) catalogue: Catalogue,
    pub(crate) registry: Arc<Registry>,
    pub(crate) store: Option<StoreAccess>,
    walked: Walked,
    dhan: PathBuf,
}

pub(crate) struct Waved<'a> {
    pub(crate) trials: &'a [Trial<'a>],
    pub(crate) threads: usize,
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
            registry,
        }) = self.on_candles(run, fields)?
        {
            let on = OnCandles {
                root: &root,
                as_of_ts,
            };
            return Ok(TrialSource {
                catalogue: candle_catalogue_of(tables, fields, document, on)?,
                registry,
                store: None,
                walked: Walked::Candles(root, candles),
                dhan,
            });
        }
        let OnArchive {
            catalogue,
            registry,
            store,
        } = self.on_archive(fields)?;
        let walked = match fields.data_mode {
            DataMode::Hybrid => {
                let (root, candles, as_of_ts) = self.candle_files(run)?;
                let on = OnCandles {
                    root: &root,
                    as_of_ts,
                };
                let on_candles = candle_catalogue_of(tables, fields, document, on)?;
                Walked::Hybrid(root, candles, Box::new(on_candles))
            }
            DataMode::PerSecond | DataMode::Ohlc => Walked::Seconds,
        };
        Ok(TrialSource {
            catalogue,
            registry,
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
                run_trials_on_candles(input, &on, extras, trials, progress, done, stop)
            }
            Walked::Hybrid(root, candles, on_candles) => {
                let hybrid = HybridRun {
                    candles: candles.on(root, Some(&self.dhan)),
                    candle_catalogue: on_candles,
                    prefer: candles.first(),
                };
                run_trials_hybrid(input, &hybrid, extras, trials, progress, done, stop)
            }
            Walked::Seconds => run_trials(input, extras, trials, threads, progress, done, stop),
        }
    }
}
