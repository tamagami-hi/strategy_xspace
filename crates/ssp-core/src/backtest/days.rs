use super::expressions::{Warm, expression_states, named_sources, warm_dates, warm_sources};
use super::input::{Extras, HeldDay, LeftOut, Progress, RowsUsed, RunError, RunInput};
use super::prior::opened_before;
use super::runner::Runner;
use super::session::{RunDays, run_days, traded_underlying};
use super::threads::each;
use super::vix::{VixDay, VixSource};
use crate::adjust::view::base_settings;
use crate::calendar::market::{Unannualised, sessions_before};
use crate::clock::Clock;
use crate::registry::market::MarketRow;
use crate::registry::minutes::MinuteRow;
use crate::results::daily::DailyRow;
use crate::results::equity::EquityPoint;
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::results::path::Stretch;
use crate::results::settings::Settings;
use crate::results::trades::Trade;
use crate::spec::document::{Document, StrategyType};
use crate::spec::expressions::ExpressionDay;
use crate::tables::RiskFreeRateRow;
use crate::view::wave_pricing::WavePricing;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use time::Date;

const PROGRESS_EVERY: Duration = Duration::from_secs(1);

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Simulated {
    pub fills: Vec<Fill>,
    pub trades: Vec<Trade>,
    pub days: Vec<DailyRow>,
    pub events: Vec<Event>,
    pub equity: Vec<EquityPoint>,
    pub path: Vec<Stretch>,
    pub left_out: Vec<LeftOut>,
    pub rows: RowsUsed,
    pub unverified_rates: bool,
    pub unknown_charges: BTreeSet<String>,
    pub largest_day: Option<HeldDay>,
}

#[derive(Debug, Clone, Copy)]
pub struct Wave<'a> {
    pub documents: &'a [Document],
    pub in_run: Option<&'a Settings>,
    pub risk_free_rates: &'a [RiskFreeRateRow],
    pub market_rows: &'a [MarketRow],
    pub minute_rows: &'a [MinuteRow],
    pub threads: usize,
    pub keep_equity: bool,
    pub entries_end: &'a [Option<u64>],
}

pub fn simulate(
    input: &RunInput<'_>,
    document: &Document,
    in_run: Option<&Settings>,
    extras: &Extras<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<Simulated, RunError> {
    let wave = Wave {
        documents: std::slice::from_ref(document),
        in_run,
        risk_free_rates: extras.risk_free_rates,
        market_rows: extras.market_rows,
        minute_rows: extras.minute_rows,
        threads: 1,
        keep_equity: true,
        entries_end: &[],
    };
    let mut simulated = simulate_wave(input, &wave, progress, stop)?;
    Ok(simulated.swap_remove(0))
}

pub fn simulate_wave(
    input: &RunInput<'_>,
    wave: &Wave<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<Vec<Simulated>, RunError> {
    let document = wave
        .documents
        .first()
        .ok_or_else(|| RunError::Unsupported("a wave holds no trial".into()))?;
    let RunDays {
        archived_dates,
        dates,
        mut days,
        mut left_out,
    } = match super::matrix::source_kind(document) {
        Some(kind) if !super::matrix::trades_options(document) => super::matrix::days(input, kind)?,
        _ => run_days(input, traded_underlying(document)?.0)?,
    };
    let run_dates: Vec<Date> = dates
        .iter()
        .copied()
        .filter(|date| !left_out.contains_key(date))
        .collect();
    let source = super::run_source::run_source(input, wave.documents)?;
    let mut clock = Clock::new(source, run_dates.iter().copied());
    let origin = document
        .filters
        .vix
        .as_ref()
        .and_then(|vix| vix.origin.as_deref());
    let mut vix = VixSource::new(
        input.archive,
        input.store,
        super::matrix::name(document),
        origin,
        &run_dates,
        super::matrix::trades_options(document),
    );
    let settings: Vec<Settings> = wave.documents.iter().map(base_settings).collect();
    let archived_dates = Arc::new(archived_dates);
    let states = expression_states(wave.documents)?;
    let warm_source = warm_sources(input, wave.documents)?;
    let warms = states.iter().flatten().any(|state| {
        let held = state.lock().unwrap_or_else(|poison| poison.into_inner());
        held.needs_warm_up()
    });
    let warm_dates = if warms {
        warm_dates(input, document)?
    } else {
        Vec::new()
    };
    let mut named_vix = named_sources(input, wave.documents, origin, &run_dates);
    let pricing = (wave.documents.len() > 1).then(WavePricing::default);
    let mut runners: Vec<Runner<'_>> = wave
        .documents
        .iter()
        .zip(&settings)
        .zip(&states)
        .enumerate()
        .map(|(place, ((document, settings), state))| Runner {
            input,
            document,
            in_run: if document.strategy_type == StrategyType::Intraday {
                wave.in_run
            } else {
                Some(settings)
            },
            risk_free_rates: wave.risk_free_rates,
            keep_equity: wave.keep_equity,
            out: Simulated::default(),
            realised_before: Some(0),
            held: None,
            archived_dates: Arc::clone(&archived_dates),
            day_ranges: Vec::new(),
            expressions: state.as_ref().map(|state| ExpressionDay {
                state,
                sessions_per_year: Err(Unannualised::NoSessions),
            }),
            market_rows: wave.market_rows,
            minute_rows: wave.minute_rows,
            warm: warms.then_some(Warm {
                source: &warm_source,
                dates: &warm_dates,
            }),
            warmed: false,
            fresh: state.as_ref().map(|state| {
                let held = state.lock().unwrap_or_else(|poison| poison.into_inner());
                held.clone()
            }),
            entries_end: wave.entries_end.get(place).copied().flatten(),
            pricing: pricing.as_ref(),
        })
        .collect();
    let first = dates.first().copied();
    let wanted: BTreeSet<Date> = first.map_or_else(BTreeSet::new, |first| {
        let windows = runners.iter().map(|runner| runner.window(first));
        windows.flatten().collect()
    });
    if !wanted.is_empty() {
        let prior_source = super::run_source::run_source(input, wave.documents)?;
        for date in wanted {
            let day = opened_before(input, document, &prior_source, date)?;
            each(&mut runners, wave.threads, |runner| {
                runner.warm_range(date, first, day.as_ref())
            })?;
        }
    }
    let total = dates.len() as u32;
    let mut largest = None;
    let mut reported: Option<Instant> = None;
    for (done, date) in dates.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return Err(RunError::Stopped);
        }
        let final_day = done + 1 == dates.len();
        match left_out.remove(date) {
            Some(out) => {
                let day = days.remove(date);
                for runner in &mut runners {
                    runner.left_out(out.clone(), day.clone(), final_day);
                }
            }
            None => {
                let (_, opened) = clock
                    .next_day_or_stop(stop)
                    .ok_or_else(|| RunError::Archive(format!("the clock has no day {date}")))?;
                if stop.load(Ordering::Relaxed) {
                    return Err(RunError::Stopped);
                }
                let vix_day = vix.next_sources(opened.as_ref().ok(), stop)?;
                let named = named_vix
                    .iter_mut()
                    .map(|(name, source)| {
                        let day = source.next_sources(opened.as_ref().ok(), stop)?;
                        Ok((name.clone(), day))
                    })
                    .collect::<Result<Vec<(String, VixDay)>, RunError>>()?;
                if let Ok(day) = &opened {
                    largest = HeldDay::larger(largest, *date, day.heap_bytes());
                }
                match opened {
                    Ok(day) => {
                        let _priced = pricing.as_ref().map(|pricing| pricing.begin(&day));
                        each(&mut runners, wave.threads, |runner| {
                            runner.note_named_vix(&named);
                            runner.day(Arc::clone(&day), vix_day.clone(), stop, final_day)
                        })?
                    }
                    Err(error) => {
                        let out = LeftOut::of_failed_open(*date, error)?;
                        for runner in &mut runners {
                            runner.left_out(out.clone(), None, final_day);
                        }
                    }
                }
            }
        }
        if final_day || reported.is_none_or(|last| last.elapsed() >= PROGRESS_EVERY) {
            reported = Some(Instant::now());
            let pnl_paise = match runners.as_slice() {
                [runner] => runner
                    .out
                    .days
                    .iter()
                    .filter(|day| !day.status.is_gap())
                    .try_fold(0i64, |sum, day| sum.checked_add(day.net_pnl?)),
                _ => None,
            };
            progress(&Progress {
                days_done: done as u32 + 1,
                days_total: total,
                pnl_paise,
            });
        }
    }
    let simulated = runners.into_iter().map(|runner| Simulated {
        largest_day: largest,
        ..runner.out
    });
    Ok(simulated.collect())
}

pub fn annualised_on(
    input: &RunInput<'_>,
    document: &Document,
    date: Date,
) -> Result<f64, Unannualised> {
    let exchange = super::session::exchange(document).map_err(|_| Unannualised::Unclassified)?;
    sessions_before(date, exchange, input.tables.holidays)
}
