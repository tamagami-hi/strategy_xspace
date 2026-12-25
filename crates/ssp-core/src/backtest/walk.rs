use super::days::{Simulated, Wave};
use super::expressions::{Warm, expression_states, warm_dates, warm_sources};
use super::input::{HeldDay, LeftOut, Progress, RunError, RunInput};
use super::prior::Past;
use super::runner::Runner;
use super::session::RunDays;
use super::source_switch::SourceSwitch;
use super::spill::RowSpill;
use super::splits::Splits;
use super::stood_in::{contracts_on, stand_ins_of, without_a_lot};
use super::threads::each;
use super::vix::{VixDay, VixSource};
use super::warm::{Warms, walk};
use super::window::warm_windows;
use crate::adjust::view::run_settings;
use crate::calendar::market::Unannualised;
use crate::clock::sources::SourceDays;
use crate::clock::{Clock, Opens, unix_second};
use crate::market_table::minutes::MinuteRow;
use crate::results::events::Event;
use crate::results::settings::Settings;
use crate::spec::document::{Document, StrategyType};
use crate::spec::expr_texts::programs;
use crate::spec::expressions::ExpressionDay;
use crate::spec::series::{DataMode, RunData};
use crate::view::warmup::newest_first;
use crate::view::wave_pricing::WavePricing;
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::sim::fill::Model;
use time::{Date, Time};

const PROGRESS_EVERY: Duration = Duration::from_secs(1);
pub const SOURCE_FALLBACK: &str = "source_fallback";

pub(super) struct Feed<'f, S: Opens<Day = SourceDays>> {
    pub(super) days: RunDays,
    pub(super) clock: Clock<S>,
    pub(super) vix: VixSource,
    pub(super) named: Vec<(String, VixSource)>,
    pub(super) model: Model,
    pub(super) candle: Option<&'f CandleDays>,
}

#[derive(Debug)]
pub(super) struct CandleDays {
    pub(super) dates: BTreeSet<Date>,
    pub(super) model: Model,
    pub(super) fallbacks: BTreeMap<Date, String>,
    pub(super) minute_rows: Vec<MinuteRow>,
}

fn switches(
    documents: &[Document],
    run: RunData,
    candle: Option<&CandleDays>,
) -> Result<Vec<Option<SourceSwitch>>, RunError> {
    let Some(_) = candle else {
        return Ok(documents.iter().map(|_| None).collect());
    };
    let states = expression_states(documents, (DataMode::Ohlc, run.1))?;
    let switched = documents.iter().zip(states).map(|(document, state)| {
        Some(SourceSwitch {
            candles: state.map(|state| {
                state
                    .into_inner()
                    .unwrap_or_else(|poison| poison.into_inner())
            }),
            remembers: programs(document).iter().any(|program| program.remembers()),
            last: None,
        })
    });
    Ok(switched.collect())
}

fn fallback(date: Date, why: &str) -> Event {
    Event {
        ts: (unix_second(date, Time::MIDNIGHT) * 1000) as i64,
        date,
        kind: SOURCE_FALLBACK.to_string(),
        leg: None,
        key: None,
        detail: json!({ "why": why }).to_string(),
    }
}

pub(super) fn walk_wave<S: Opens<Day = SourceDays>>(
    input: &RunInput<'_>,
    wave: &Wave<'_>,
    feed: Feed<'_, S>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<Vec<Simulated>, RunError> {
    let document = wave
        .documents
        .first()
        .ok_or_else(|| RunError::Unsupported("a wave holds no trial".into()))?;
    let Feed {
        days:
            RunDays {
                archived_dates,
                dates,
                mut days,
                mut left_out,
            },
        mut clock,
        mut vix,
        named: mut named_vix,
        model,
        candle,
    } = feed;
    let splits = Splits::of(input, document);
    let no_lot = stand_ins_of(document, input.catalogue).no_lot;
    let special_sessions = input.fields.special_sessions;
    let settings: Vec<Settings> = wave
        .documents
        .iter()
        .map(|document| run_settings(document, special_sessions))
        .collect();
    let archived_dates = Arc::new(archived_dates);
    let fields = &input.fields;
    let states = expression_states(wave.documents, (fields.data_mode, fields.bar_timeframe))?;
    let mut switched = switches(
        wave.documents,
        (fields.data_mode, fields.bar_timeframe),
        candle,
    )?;
    let warm_source = warm_sources(input, wave.documents)?;
    let warms = states.iter().flatten().any(|state| {
        let held = state.lock().unwrap_or_else(|poison| poison.into_inner());
        held.needs_warm_up()
    });
    let held = wave.prepared.and_then(|prepared| prepared.warm_dates);
    let warm_dates = match (warms, held) {
        (false, _) => Vec::new(),
        (true, Some(held)) => held.to_vec(),
        (true, None) => warm_dates(input, document, None)?,
    };
    let pricing = (wave.documents.len() > 1).then(WavePricing::default);
    let folders = wave.prepared.and_then(|prepared| prepared.spill);
    let mut spills = Vec::with_capacity(wave.documents.len());
    for place in 0..wave.documents.len() {
        let folder = folders.and_then(|folders| folders.get(place));
        spills.push(folder.map(|folder| RowSpill::create(folder)).transpose()?);
    }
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
            keep: wave.keep,
            out: Simulated::default(),
            realised_before: Some(0),
            held: None,
            cycle_from: None,
            cycle_days: Vec::new(),
            waiting: Vec::new(),
            archived_dates: Arc::clone(&archived_dates),
            past: Past::default(),
            expressions: state.as_ref().map(|state| ExpressionDay {
                state,
                sessions_per_year: Err(Unannualised::NoSessions),
            }),
            market_rows: wave.market_rows,
            minute_rows: wave.minute_rows,
            warm: warms.then_some(Warm { dates: &warm_dates }),
            warmed: false,
            fresh: state.as_ref().map(|state| {
                let held = state.lock().unwrap_or_else(|poison| poison.into_inner());
                held.clone()
            }),
            switch: switched.get_mut(place).and_then(Option::take),
            entries_end: wave.entries_end.get(place).copied().flatten(),
            pricing: pricing.as_ref(),
            ticks: wave.ticks,
            model,
            today: None,
            daily: wave.daily.and_then(|spots| {
                let lookback = super::daily::lookback(document);
                (lookback > 0).then(|| spots.view(lookback))
            }),
            spill: spills.get_mut(place).and_then(Option::take),
            marks: Default::default(),
            splits: &splits,
            last: None,
            split_met: None,
        })
        .collect();
    let first = dates.first().copied();
    let windows_cold = warm_windows(input, wave, (&mut runners, &splits), first, stop)?;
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
                let why = candle.and_then(|days| days.fallbacks.get(date));
                if let Some(why) = why {
                    for runner in &mut runners {
                        runner.note_events([fallback(*date, why)]);
                    }
                }
                let (_, opened) = clock
                    .next_day_or_stop(stop)
                    .ok_or_else(|| RunError::Archive(format!("the clock has no day {date}")))?;
                if stop.load(Ordering::Relaxed) {
                    return Err(RunError::Stopped);
                }
                let walked = candle.filter(|days| days.dates.contains(date));
                let today = walked.map_or(model, |days| days.model);
                let rows: &[MinuteRow] = walked.map_or(wave.minute_rows, |days| &days.minute_rows);
                for runner in &mut runners {
                    runner.walk_on(*date, walked.is_some());
                }
                let (vix_day, named) = match walked {
                    Some(_) => (
                        VixSource::Own.next_sources(opened.as_ref().ok(), stop)?,
                        Vec::new(),
                    ),
                    None => {
                        let vix_day = vix.next_sources(opened.as_ref().ok(), stop)?;
                        let named = named_vix
                            .iter_mut()
                            .map(|(name, source)| {
                                let day = source.next_sources(opened.as_ref().ok(), stop)?;
                                Ok((name.clone(), day))
                            })
                            .collect::<Result<Vec<(String, VixDay)>, RunError>>()?;
                        (vix_day, named)
                    }
                };
                if let Ok(day) = &opened {
                    largest = HeldDay::larger(largest, *date, day.heap_bytes());
                }
                match opened {
                    Ok(day) => {
                        let _priced = pricing.as_ref().map(|pricing| pricing.begin(&day));
                        let fused = !runners.iter().any(Runner::warms_today);
                        each(&mut runners, wave.threads, |runner| {
                            runner.model = today;
                            runner.minute_rows = rows;
                            runner.note_named_vix(&named);
                            let own = runner.document;
                            let lacks = || {
                                let traded = match no_lot.is_empty() {
                                    true => Vec::new(),
                                    false => contracts_on(own, &day),
                                };
                                without_a_lot(&no_lot, &traded)
                            };
                            let refused = splits.refuses(own, &day).or_else(lacks);
                            if let Some(unscaled) = refused {
                                let out = LeftOut::before_split(*date, unscaled);
                                runner.left_out(out, None, final_day);
                                return Ok(());
                            }
                            runner.open(Arc::clone(&day), vix_day.clone())?;
                            match fused {
                                true => runner.close(stop, final_day),
                                false => Ok(()),
                            }
                        })?;
                        if !fused {
                            let split = splits.unread_before(*date);
                            let readable =
                                |day: &Date| split.is_none_or(|split| *day >= split.first_day);
                            let mut warm = newest_first(warm_dates.iter().copied(), *date);
                            let unread = warm.iter().copied().find(|day| !readable(day));
                            warm.retain(readable);
                            walk(&warm_source, &warm, &mut runners, wave.threads, stop)?;
                            if let Some((split, day)) = split.zip(unread) {
                                let why = Err(super::splits::unread(split).message);
                                for runner in runners.iter_mut().filter(|runner| runner.short()) {
                                    runner.take(day, &why);
                                }
                            }
                            each(&mut runners, wave.threads, |runner| {
                                runner.close(stop, final_day)
                            })?
                        }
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
        for runner in &mut runners {
            runner.spill_day()?;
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
    let days_opened_cold = named_vix
        .iter()
        .map(|(_, source)| source.days_opened_cold())
        .sum::<u32>()
        + windows_cold
        + clock.days_opened_cold()
        + vix.days_opened_cold();
    let simulated = runners.into_iter().map(|runner| Simulated {
        largest_day: largest,
        days_opened_cold,
        ..runner.out
    });
    Ok(simulated.collect())
}
