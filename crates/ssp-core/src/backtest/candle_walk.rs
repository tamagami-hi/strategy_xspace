use super::candle::{
    CandleRun, Profile, Survey, Unread, candle_days, sale_ticks, sale_ticks_each, survey,
};
use super::candle_run::{TrialRan, finished, minute_reads};
use super::candle_sources::{grouped, walker_of};
use super::candle_stock::{Walker, stock_run_days};
use super::candle_survey::{SurveyBook, Surveying};
use super::candle_trials::Told;
use super::daily::{group_spots, lookback};
use super::days::{Keep, Simulated, Wave};
use super::input::{Extras, Progress, RunError, RunInput, RunSummary};
use super::purge::{Settled, settled};
use super::run::applied;
use super::session::RunDays;
use super::threads::each;
use super::trials::{LIVE_TRIAL_BYTES, Trial, TrialProgress, WAVE_BUDGET_BYTES};
use super::vix::VixSource;
use super::walk::{Feed, walk_wave};
use crate::candles::daily::DailySpots;
use crate::clock::Clock;
use crate::costs::ticks::SaleTicks;
use crate::market_table::minutes::Pricing;
use crate::sim::fill::Model;
use crate::spec::document::Document;
use std::cell::Cell;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::Date;

pub const CANDLE_DAY_STATE_BYTES: usize = 64 * 1024;

pub(super) struct Member<'m> {
    pub(super) place: usize,
    pub(super) document: &'m Document,
    pub(super) given: &'m Document,
    pub(super) folder: &'m Path,
}

type Heard<'h> = (
    &'h mut dyn FnMut(&Progress, usize),
    &'h mut dyn FnMut(usize, RunSummary),
);

struct CandleWalk {
    source: Walker,
    days: RunDays,
    survey: Survey,
    book: Option<Arc<SurveyBook>>,
    ticks: Option<SaleTicks>,
    unread: Unread,
    daily: Option<DailySpots>,
    model: Model,
}

struct Finishing<'m> {
    member: &'m Member<'m>,
    ran: Option<TrialRan>,
    dropped: Option<usize>,
    summary: Option<Result<RunSummary, RunError>>,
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
    let (days, surveyed, book) = match &source {
        Walker::Index(path) => {
            let mut days = candle_days(candles.root, path.underlying(), path.timeframe(), range)?;
            let reads: BTreeSet<_> = applied.iter().flat_map(minute_reads).collect();
            let reads: Vec<_> = reads.into_iter().collect();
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
    })
}

impl CandleWalk {
    fn wave<'w>(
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
            minute_rows: &self.survey.minute_rows,
            threads,
            keep: Keep::RUN,
            entries_end,
            ticks: self.ticks.as_ref(),
            prepared: None,
            daily: self.daily.as_ref(),
        }
    }

    fn walked(
        &self,
        input: &RunInput<'_>,
        wave: &Wave<'_>,
        progress: &mut dyn FnMut(&Progress),
        stop: &AtomicBool,
    ) -> Result<Vec<Simulated>, RunError> {
        let dates = self.days.run_dates();
        let (vix, named, model, days) = (VixSource::Own, Vec::new(), self.model, self.days.clone());
        match &self.book {
            Some(book) => {
                let surveying = Surveying {
                    walker: self.source.clone(),
                    book: Arc::clone(book),
                };
                let clock = Clock::new(surveying, dates);
                let feed = Feed {
                    clock,
                    vix,
                    named,
                    model,
                    days,
                    candle: None,
                };
                walk_wave(input, wave, feed, progress, stop)
            }
            None => {
                let clock = Clock::new(self.source.clone(), dates);
                let feed = Feed {
                    clock,
                    vix,
                    named,
                    model,
                    days,
                    candle: None,
                };
                walk_wave(input, wave, feed, progress, stop)
            }
        }
    }

    fn refused(&self) -> BTreeSet<Date> {
        self.book
            .as_ref()
            .map(|book| book.refused())
            .unwrap_or_default()
    }

    fn unread(&self) -> Result<(), RunError> {
        let refused = self.refused();
        let walked = self.unread.iter().find(|(date, _)| !refused.contains(date));
        match walked {
            Some((_, error)) => Err(RunError::Unsupported(error.to_string())),
            None => Ok(()),
        }
    }

    fn surveyed(&self) -> Option<Survey> {
        self.book.as_ref().map(|book| book.survey())
    }

    fn label(&self, applied: &Document) -> Option<String> {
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

pub(super) fn walk_group(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    extras: &Extras<'_>,
    (source, members): (Walker, &[Member<'_>]),
    (threads, embargo): (usize, Option<usize>),
    (heard_day, heard_done): Heard<'_>,
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let applied: Vec<Document> = members
        .iter()
        .map(|member| applied(member.document))
        .collect();
    let walk = prepared(input, candles, extras, (source, &applied), stop)?;
    let size = candle_wave_size(members.len(), threads, walk.days.run_dates().len());
    for (wave_members, wave_applied) in members.chunks(size).zip(applied.chunks(size)) {
        let entries_end = vec![None; wave_members.len()];
        let wave = walk.wave(extras, (wave_applied, &entries_end), threads);
        let running = wave_members.len();
        let results = walk.walked(input, &wave, &mut |day| heard_day(day, running), stop)?;
        walk.unread()?;
        let mut rewalk = |shorter: &Wave<'_>| walk.walked(input, shorter, &mut |_| {}, stop);
        let results = settled(&wave, results, embargo, &mut rewalk)?;
        let surveyed = walk.surveyed();
        let mut finishing: Vec<Finishing<'_>> = wave_members
            .iter()
            .zip(wave_applied)
            .zip(results)
            .map(|((member, applied), settled)| {
                let Settled { simulated, dropped } = settled;
                Finishing {
                    member,
                    ran: Some(TrialRan {
                        document: member.document.clone(),
                        applied: applied.clone(),
                        simulated,
                        daily: walk.label(applied),
                    }),
                    dropped,
                    summary: None,
                }
            })
            .collect();
        each(&mut finishing, threads, |bundle| {
            let one = RunInput {
                document: bundle.member.given,
                folder: bundle.member.folder,
                ..*input
            };
            let rates = extras.risk_free_rates;
            let shared = (&walk.source, surveyed.as_ref().unwrap_or(&walk.survey));
            bundle.summary = bundle
                .ran
                .take()
                .map(|ran| finished(&one, candles, rates, shared, ran, (bundle.dropped, None)));
            Ok(())
        })?;
        let mut first = None;
        for bundle in finishing {
            match bundle.summary {
                Some(Ok(summary)) => heard_done(bundle.member.place, summary),
                Some(Err(error)) => {
                    first.get_or_insert(error);
                }
                None => {}
            }
        }
        if let Some(error) = first {
            return Err(error);
        }
    }
    Ok(())
}

pub(super) fn walk_groups(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    extras: &Extras<'_>,
    (documents, trials): (&[Document], &[Trial<'_>]),
    threads: usize,
    (progress, done): Told<'_>,
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let fields = &input.fields;
    let groups = grouped(
        candles,
        documents,
        fields.bar_timeframe,
        input.tables.sessions,
    )?;
    let total = trials.len();
    let finished = Cell::new(0);
    let days = Cell::new((0, 0));
    let progress = std::cell::RefCell::new(progress);
    let told = |running: usize| {
        let (days_done, days_total) = days.get();
        (progress.borrow_mut())(&TrialProgress {
            trials_done: finished.get(),
            trials_running: running,
            trials_total: total,
            days_done,
            days_total,
        });
    };
    for (key, places) in groups {
        let members: Vec<Member<'_>> = places
            .iter()
            .filter_map(|place| {
                let (document, trial) = (documents.get(*place)?, trials.get(*place)?);
                Some(Member {
                    place: *place,
                    document,
                    given: document,
                    folder: trial.folder,
                })
            })
            .collect();
        let mut heard_day = |day: &Progress, running: usize| {
            days.set((day.days_done, day.days_total));
            told(running);
        };
        let mut heard_done = |place: usize, summary: RunSummary| {
            finished.set(finished.get() + 1);
            done(place, &summary);
            told(0);
        };
        walk_group(
            input,
            candles,
            extras,
            (key.walker, &members),
            (threads, extras.embargo),
            (&mut heard_day, &mut heard_done),
            stop,
        )?;
    }
    Ok(())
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
    let member = Member {
        place: 0,
        document,
        given: input.document,
        folder: input.folder,
    };
    let mut summary = None;
    walk_group(
        input,
        candles,
        extras,
        (walker, std::slice::from_ref(&member)),
        (1, None),
        (&mut |day, _| progress(day), &mut |_, ran| {
            summary = Some(ran)
        }),
        stop,
    )?;
    summary.ok_or_else(|| RunError::Unsupported("a run on candles wrote no summary".into()))
}
