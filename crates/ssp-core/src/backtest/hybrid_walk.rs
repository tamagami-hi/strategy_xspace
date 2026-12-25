use super::candle::{Profile, sale_ticks};
use super::candle_sources::{CandleKey, candle_key};
use super::candle_stock::{Walker, share_scale};
use super::candle_walk::CandleWalk;
use super::expressions::{named_sources, named_vix, warm_sources};
use super::hybrid::{HybridRun, Prefer};
use super::hybrid_days::{HybridSource, hybrid_days};
use super::hybrid_stock::stock_hybrid_days;
use super::input::{Extras, FillModel, RunError, RunInput};
use super::run_source::{RunSource, run_source};
use super::splits::rows_of;
use super::vix::{VixSource, vix_from_own_day, vix_origin};
use super::walk::{CandleDays, Feed};
use crate::candles::share_scale::ScaleTables;
use crate::clock::sources::Sources;
use crate::market_table::minutes::Pricing;
use crate::spec::document::Document;
use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;
use time::Date;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct HybridKey {
    candles: CandleKey,
    seconds: RunSource,
    warm: Sources,
    vix: Option<String>,
    named: BTreeSet<String>,
}

#[derive(Debug)]
pub(super) struct HybridSide {
    prefer: Prefer,
    candle: CandleDays,
}

pub(super) fn hybrid_key(
    input: &RunInput<'_>,
    hybrid: &HybridRun<'_>,
    applied: &Document,
) -> Result<HybridKey, RunError> {
    let documents = std::slice::from_ref(applied);
    let origin = vix_origin(applied);
    let walked = (input.fields.bar_timeframe, input.tables.sessions);
    Ok(HybridKey {
        candles: candle_key(&hybrid.candles, applied, walked)?,
        seconds: run_source(input, documents)?,
        warm: warm_sources(input, documents)?,
        vix: origin.map(str::to_string),
        named: named_vix(documents, origin),
    })
}

pub(super) fn prepared(
    input: &RunInput<'_>,
    hybrid: &HybridRun<'_>,
    extras: &Extras<'_>,
    (key, applied): (HybridKey, &[Document]),
    stop: &AtomicBool,
) -> Result<CandleWalk, RunError> {
    let first = applied
        .first()
        .ok_or_else(|| RunError::Unsupported("a wave holds no trial".into()))?;
    let candles = &hybrid.candles;
    let tables = ScaleTables {
        rates: extras.risk_free_rates,
        holidays: input.tables.holidays,
    };
    let rows = rows_of(first, input.catalogue);
    let share = share_scale(candles.root, first, &rows, tables);
    let source = key.candles.walker.with_share(share.clone());
    let reads = key.candles.reads;
    let mut split = match &source {
        Walker::Stock(stock) => {
            let traded = (first, stock.symbol(), hybrid.prefer);
            stock_hybrid_days(input, traded, (stock, candles.root), stop)?
        }
        Walker::Index(path) => {
            let profile = (!reads.is_empty()).then_some(Profile {
                reads: &reads,
                pricing: Pricing {
                    rates: extras.risk_free_rates,
                    sessions: input.tables.sessions,
                },
            });
            let walked = (path, candles.root, profile);
            hybrid_days(input, (first, hybrid.prefer), walked, stop)?
        }
    };
    let run_dates = split.days.run_dates();
    let ticks = sale_ticks(candles, first, &run_dates, input.tables.ticks)?;
    let ticks = ticks.map(|ticks| ticks.with_share(share));
    let fields = &input.fields;
    let side = HybridSide {
        prefer: hybrid.prefer,
        candle: CandleDays {
            dates: split.on_candles,
            model: FillModel::NextBarOpen.on_candles(candles.slippage_paise)?,
            fallbacks: split.fallbacks,
            minute_rows: std::mem::take(&mut split.survey.minute_rows),
        },
    };
    Ok(CandleWalk {
        source,
        days: split.days,
        survey: split.survey,
        book: None,
        ticks,
        unread: Vec::new(),
        daily: None,
        model: fields.fill_model.per_second(fields.fill_delay_seconds)?,
        hybrid: Some(side),
    })
}

impl HybridSide {
    pub(super) fn prefer(&self) -> Prefer {
        self.prefer
    }

    pub(super) fn feed<'w>(
        &'w self,
        walk: &'w CandleWalk,
        input: &RunInput<'_>,
        documents: &[Document],
    ) -> Result<Feed<'w, HybridSource>, RunError> {
        let first = documents
            .first()
            .ok_or_else(|| RunError::Unsupported("a wave holds no trial".into()))?;
        let on_candles = &self.candle.dates;
        let mut seconds: Vec<Date> = walk.days.run_dates();
        seconds.retain(|date| !on_candles.contains(date));
        let origin = vix_origin(first);
        let source = HybridSource {
            seconds: run_source(input, documents)?,
            candles: walk.source.clone(),
            on_candles: on_candles.clone(),
        };
        Ok(Feed {
            vix: VixSource::new(
                input.archive,
                input.store,
                super::matrix::name(first),
                origin,
                &seconds,
                vix_from_own_day(first),
            ),
            named: named_sources(input, documents, origin, &seconds),
            candle: Some(&self.candle),
            ..walk.feed(source)
        })
    }
}
