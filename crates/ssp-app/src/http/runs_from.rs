use crate::catalogue::Catalogues;
use crate::http::chain_expiries::ChainExpiries;
use crate::http::coarse_days::CoarseDays;
use serde_json::{Value, json};
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::calendar::CandleDate;
use ssp_core::candles::names::Timeframe;
use ssp_core::catalogue::candles::ChainExpiry;
use ssp_core::catalogue::runs_from::{RunsFrom, index_runs_from, stock_runs_from};
use std::collections::BTreeMap;
use std::path::Path;
use time::Date;

const RUNS_FROM: &str = "runs_from";

#[derive(Clone, Copy)]
pub(crate) struct Judge<'a> {
    pub(crate) catalogues: &'a Catalogues,
    pub(crate) root: &'a Path,
    pub(crate) kept: &'a ChainExpiries,
}

impl Judge<'_> {
    pub(crate) fn index(
        self,
        name: &str,
        (minutes, coarse): (&[Date], Option<&CoarseDays>),
        known: &BTreeMap<Date, Date>,
    ) -> Option<RunsFrom> {
        let underlying = Underlying::from_name(name)?;
        let mut chain = coarse.cloned().unwrap_or_default();
        chain.extend(minutes.iter().map(|date| (*date, Timeframe::MINUTE)));
        let at = (self.root, Timeframe::MINUTE);
        let found = self.catalogues.judged(at, self.kept, |inputs| {
            index_runs_from(inputs, underlying, &chain, known)
        });
        self.kept.keep();
        found
    }

    pub(crate) fn stock(
        self,
        symbol: &str,
        days: &[CandleDate],
        known: &BTreeMap<Date, Date>,
    ) -> Option<RunsFrom> {
        let at = (self.root, Timeframe::MINUTE);
        self.catalogues.judged(at, self.kept, |inputs| {
            stock_runs_from(inputs, symbol, days, known)
        })
    }
}

pub(crate) fn with_runs_from(mut answer: Value, found: Option<RunsFrom>) -> Value {
    if let Some(found) = found {
        let shown = found.into_iter();
        let shown =
            shown.map(|(instrument, first)| (instrument, first.map(|date| date.to_string())));
        answer[RUNS_FROM] = json!(shown.collect::<BTreeMap<_, _>>());
    }
    answer
}
