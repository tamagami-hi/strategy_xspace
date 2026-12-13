use crate::db::runs::RunRow;
use crate::jobs::builder::{Builder, Tables};
use crate::jobs::builder_work::{OnCandles, Source, candle_catalogue_of};
use crate::jobs::lot_refresh::KEPT_FOLDER;
use crate::run_candles::RunCandles;
use ssp_core::backtest::candle_trials::run_trials_on_candles;
use ssp_core::backtest::input::RunFields;
use ssp_core::backtest::trials::{Trial, TrialProgress, run_trials};
use ssp_core::backtest::{Extras, RunError, RunInput, RunSummary};
use ssp_core::catalogue::build::Query;
use ssp_core::catalogue::object::Catalogue;
use ssp_core::registry::table::Registry;
use ssp_core::spec::document::Document;
use ssp_core::store::day_source::StoreAccess;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;

pub(crate) struct TrialSource {
    pub(crate) catalogue: Catalogue,
    pub(crate) registry: Registry,
    pub(crate) store: Option<StoreAccess>,
    candles: Option<(PathBuf, RunCandles)>,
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
                registry: *registry,
                store: None,
                candles: Some((root, candles)),
                dhan: self.app_data.join(KEPT_FOLDER),
            });
        }
        let query = Query {
            from: Some(fields.date_from),
            to: Some(fields.date_to),
            include_untrusted_days: fields.include_untrusted_days,
        };
        Ok(TrialSource {
            catalogue: self
                .catalogues
                .answer(&query)
                .ok_or("the catalogue is not built")?,
            registry: self
                .catalogues
                .registry()
                .ok_or("the registry is not read")?,
            store: self.store_of(fields),
            candles: None,
            dhan: self.app_data.join(KEPT_FOLDER),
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
        match &self.candles {
            Some((root, candles)) => {
                let on = candles.on(root, Some(&self.dhan));
                run_trials_on_candles(input, &on, extras, trials, progress, done, stop)
            }
            None => run_trials(input, extras, trials, threads, progress, done, stop),
        }
    }
}
