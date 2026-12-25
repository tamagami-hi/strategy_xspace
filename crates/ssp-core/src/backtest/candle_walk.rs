use super::candle::{
    CandleRun, Profile, Survey, Unread, candle_days, sale_ticks, sale_ticks_each, survey,
};
use super::candle_run::minute_reads;
use super::candle_sources::{grouped, walker_of};
use super::candle_stock::{Walker, share_scale, stock_run_days};
use super::candle_survey::{SurveyBook, Surveying};
use super::candle_trials::Told;
use super::daily::{group_spots, lookback};
use super::days::{Keep, Simulated, Wave};
use super::groups::{Walking, walk_alone, walk_trials};
use super::hybrid::Prefer;
use super::hybrid_walk::HybridSide;
use super::input::{Extras, Progress, RunError, RunInput, RunSummary};
use super::run::applied;
use super::session::RunDays;
use super::splits::rows_of;
use super::trials::{LIVE_TRIAL_BYTES, Trial, WAVE_BUDGET_BYTES};
use super::vix::VixSource;
use super::walk::{Feed, walk_wave};
use crate::candles::daily::DailySpots;
use crate::candles::share_scale::ScaleTables;
use crate::clock::sources::SourceDays;
use crate::clock::{Clock, Opens};
use crate::costs::ticks::SaleTicks;
use crate::market_table::minutes::Pricing;
use crate::sim::fill::Model;
use crate::spec::document::Document;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::Date;

pub const CANDLE_DAY_STATE_BYTES: usize = 64 * 1024;

pub(super) struct CandleWalk {
    pub(super) source: Walker,
    pub(super) days: RunDays,
    pub(super) survey: Survey,
    pub(super) book: Option<Arc<SurveyBook>>,
    pub(super) ticks: Option<SaleTicks>,
    pub(super) unread: Unread,
    pub(super) daily: Option<DailySpots>,
    pub(super) model: Model,
    pub(super) hybrid: Option<HybridSide>,
}

pub(super) fn candle_wave_size(trials: usize, threads: usize, days: usize) -> usize {
    let state = LIVE_TRIAL_BYTES.saturating_add(days.saturating_mul(CANDLE_DAY_STATE_BYTES));
    (WAVE_BUDGET_BYTES / state.max(1))
        .max(threads)
        .clamp(1, trials.max(1))
}

fn prepared(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    extras: &Extras<'_>,
    (source, applied): (Walker, &[Document]),
    stop: &AtomicBool,
) -> Result<CandleWalk, RunError> {
    let first = applied
        .first()
        .ok_or_else(|| RunError::Unsupported("a wave holds no trial".into()))?;
    let range = (input.fields.date_from, input.fields.date_to);
    let tables = ScaleTables {
        rates: extras.risk_free_rates,
        holidays: input.tables.holidays,
    };
    let rows = rows_of(first, input.catalogue);
    let share = share_scale(candles.root, first, &rows, tables);
    let source = source.with_share(share.clone());
    let (days, surveyed, book) = match &source {
        Walker::Index(path) => {
            let mut days = candle_days(candles.root, path.underlying(), path.timeframe(), range)?;
            let reads = minute_reads(first);
            let profile = (!reads.is_empty()).then_some(Profile {
                reads: &reads,
                pricing: Pricing {
                    rates: extras.risk_free_rates,
                    sessions: input.tables.sessions,
                },
            });
            match profile {
                Some(_) => {
                    let surveyed = survey(path, &mut days, profile, stop)?;
                    (days, surveyed, None)
                }
                None => (days, Survey::default(), Some(Arc::default())),
            }
        }
        Walker::Stock(stock) => {
            let days = stock_run_days(candles.root, (first, stock.symbol()), range)?;
            (days, Survey::default(), Some(Arc::default()))
        }
    };
    let run_dates = days.run_dates();
    let nse = input.tables.ticks;
    let (ticks, unread) = match book {
        Some(_) => sale_ticks_each(candles, first, &run_dates, nse)?,
        None => (sale_ticks(candles, first, &run_dates, nse)?, Vec::new()),
    };
    let ticks = ticks.map(|ticks| ticks.with_share(share));
    let daily = match &source {
        Walker::Index(_) => {
            let earlier = (candles.root, input.tables.holidays);
            group_spots(applied, earlier, &run_dates, stop)?
        }
        Walker::Stock(_) => None,
    };
    Ok(CandleWalk {
        source,
        days,
        survey: surveyed,
        book,
        ticks,
        unread,
        daily,
        model: input.fields.fill_model.on_candles(candles.slippage_paise)?,
        hybrid: None,
    })
}

impl CandleWalk {
    pub(super) fn wave_size(&self, trials: usize, threads: usize) -> usize {
        candle_wave_size(trials, threads, self.days.run_dates().len())
    }

    pub(super) fn prefer(&self) -> Option<Prefer> {
        self.hybrid.as_ref().map(HybridSide::prefer)
    }

    pub(super) fn wave<'w>(
        &'w self,
        extras: &'w Extras<'_>,
        (documents, entries_end): (&'w [Document], &'w [Option<u64>]),
        threads: usize,
    ) -> Wave<'w> {
        Wave {
            documents,
            in_run: None,
            risk_free_rates: extras.risk_free_rates,
            market_rows: extras.market_rows,
            minute_rows: match &self.hybrid {
                Some(_) => extras.minute_rows,
                None => &self.survey.minute_rows,
            },
            threads,
            keep: Keep::RUN,
            entries_end,
            ticks: self.ticks.as_ref(),
            prepared: None,
            daily: self.daily.as_ref(),
        }
    }

    pub(super) fn feed<S: Opens<Day = SourceDays>>(&self, source: S) -> Feed<'_, S> {
        Feed {
            clock: Clock::new(source, self.days.run_dates()),
            vix: VixSource::Own,
            named: Vec::new(),
            model: self.model,
            days: self.days.clone(),
            candle: None,
        }
    }

    pub(super) fn walked(
        &self,
        input: &RunInput<'_>,
        wave: &Wave<'_>,
        progress: &mut dyn FnMut(&Progress),
        stop: &AtomicBool,
    ) -> Result<Vec<Simulated>, RunError> {
        if let Some(hybrid) = &self.hybrid {
            let feed = hybrid.feed(self, input, wave.documents)?;
            return walk_wave(input, wave, feed, progress, stop);
        }
        match &self.book {
            Some(book) => {
                let surveying = Surveying {
                    walker: self.source.clone(),
                    book: Arc::clone(book),
                };
                walk_wave(input, wave, self.feed(surveying), progress, stop)
            }
            None => walk_wave(input, wave, self.feed(self.source.clone()), progress, stop),
        }
    }

    fn refused(&self) -> BTreeSet<Date> {
        self.book
            .as_ref()
            .map(|book| book.refused())
            .unwrap_or_default()
    }

    pub(super) fn unread(&self) -> Result<(), RunError> {
        let refused = self.refused();
        let walked = self.unread.iter().find(|(date, _)| !refused.contains(date));
        match walked {
            Some((_, error)) => Err(RunError::Unsupported(error.to_string())),
            None => Ok(()),
        }
    }

    pub(super) fn surveyed(&self) -> Option<Survey> {
        self.book.as_ref().map(|book| book.survey())
    }

    pub(super) fn label(&self, applied: &Document) -> Option<String> {
        let lookback = lookback(applied);
        let spots = self.daily.as_ref().filter(|_| lookback > 0)?;
        let refused = self.refused();
        let dates = self.days.run_dates();
        let mut walked = dates.iter().filter(|date| !refused.contains(date));
        let first = *walked.next()?;
        let last = walked.next_back().copied().unwrap_or(first);
        spots.view(lookback).label_between(first, last)
    }
}

pub(super) fn walk_groups(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    extras: &Extras<'_>,
    trials: (&[Document], &[Trial<'_>]),
    threads: usize,
    told: Told<'_>,
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let (bar, sessions) = (input.fields.bar_timeframe, input.tables.sessions);
    let groups = grouped(candles, trials.0, bar, sessions)?;
    let walking = Walking {
        input,
        candles,
        extras,
        threads,
        stop,
    };
    walk_trials(
        &walking,
        trials,
        groups,
        |key, applied| prepared(input, candles, extras, (key.walker, applied), stop),
        told,
    )
}

pub(super) fn walk_one(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    extras: &Extras<'_>,
    document: &Document,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<RunSummary, RunError> {
    let fields = &input.fields;
    let walker = walker_of(
        candles,
        &applied(document),
        (fields.bar_timeframe, input.tables.sessions),
    )?;
    let walking = Walking {
        input,
        candles,
        extras,
        threads: 1,
        stop,
    };
    walk_alone(
        &walking,
        document,
        |applied| prepared(input, candles, extras, (walker, applied), stop),
        progress,
    )
}
