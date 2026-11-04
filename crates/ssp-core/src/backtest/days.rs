use super::carry::Holding;
use super::day::{DayRun, DaySetup, Start};
use super::expressions::{Warm, expression_states, named_sources, session_close};
use super::input::{Extras, LeftOut, Progress, RowsUsed, RunError, RunInput};
use super::session::{RunDays, run_days, traded_underlying};
use super::vix::{VixDay, VixSource};
use crate::adjust::view::base_settings;
use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::calendar::days::IndexDay;
use crate::clock::sources::SourceDays;
use crate::clock::{Clock, ClockError};
use crate::metrics::stats::annual::sessions_per_year;
use crate::registry::market::MarketRow;
use crate::results::daily::{DailyRow, DayStatus};
use crate::results::equity::EquityPoint;
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::results::path::Stretch;
use crate::results::settings::{DayOfWeek, Settings};
use crate::results::trades::Trade;
use crate::spec::breakout::{DayRange, prior_range};
use crate::spec::document::{Document, StrategyType};
use crate::spec::expressions::{ExpressionDay, Expressions};
use crate::spec::series::ChainColumn;
use crate::tables::RiskFreeRateRow;
use crate::view::series::PriceSeries;
use std::collections::{BTreeMap, BTreeSet};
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
}

pub fn column_of(column: ChainColumn) -> Column {
    match column {
        ChainColumn::Ltp => Column::Price(PriceField::Ltp),
        ChainColumn::Bid => Column::Price(PriceField::Bid),
        ChainColumn::Ask => Column::Price(PriceField::Ask),
        ChainColumn::BidQty => Column::Quantity(QuantityField::BidQty),
        ChainColumn::AskQty => Column::Quantity(QuantityField::AskQty),
        ChainColumn::Oi => Column::Quantity(QuantityField::Oi),
        ChainColumn::Volume => Column::Quantity(QuantityField::Volume),
    }
}

struct Runner<'a> {
    input: &'a RunInput<'a>,
    document: &'a Document,
    in_run: Option<&'a Settings>,
    risk_free_rates: &'a [RiskFreeRateRow],
    keep_equity: bool,
    out: Simulated,
    realised_before: Option<i64>,
    held: Option<Holding<'a>>,
    archived_dates: Arc<BTreeSet<Date>>,
    day_ranges: Vec<DayRange>,
    expressions: Option<ExpressionDay<'a>>,
    market_rows: &'a [MarketRow],
    warm: Option<Warm<'a>>,
}

#[derive(Debug, Clone, Copy)]
pub struct Wave<'a> {
    pub documents: &'a [Document],
    pub in_run: Option<&'a Settings>,
    pub risk_free_rates: &'a [RiskFreeRateRow],
    pub market_rows: &'a [MarketRow],
    pub threads: usize,
    pub keep_equity: bool,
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
        threads: 1,
        keep_equity: true,
    };
    let mut simulated = simulate_wave(input, &wave, progress, stop)?;
    Ok(simulated.swap_remove(0))
}

fn each<'a>(
    runners: &mut [Runner<'a>],
    threads: usize,
    work: impl Fn(&mut Runner<'a>) -> Result<(), RunError> + Sync,
) -> Result<(), RunError> {
    if threads <= 1 || runners.len() <= 1 {
        return runners.iter_mut().try_for_each(work);
    }
    let size = runners.len().div_ceil(threads);
    std::thread::scope(|scope| {
        let work = &work;
        let handles: Vec<_> = runners
            .chunks_mut(size)
            .map(|chunk| scope.spawn(move || chunk.iter_mut().try_for_each(work)))
            .collect();
        handles.into_iter().try_for_each(|handle| {
            handle
                .join()
                .unwrap_or_else(|_| Err(RunError::Unsupported("a trial's thread panicked".into())))
        })
    })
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
    let source = super::matrix::run_source(input, wave.documents)?;
    let mut clock = Clock::new(source, run_dates.iter().copied());
    let origin = document
        .filters
        .vix
        .as_ref()
        .and_then(|vix| vix.origin.as_deref());
    let mut vix = VixSource::new(
        input.archive,
        super::matrix::name(document),
        origin,
        &run_dates,
        super::matrix::trades_options(document),
    );
    let settings: Vec<Settings> = wave.documents.iter().map(base_settings).collect();
    let archived_dates = Arc::new(archived_dates);
    let states = expression_states(wave.documents)?;
    let warm_source = super::matrix::warm_sources(input, wave.documents)?;
    let warms = states.iter().flatten().any(|state| {
        let held = state.lock().unwrap_or_else(|poison| poison.into_inner());
        held.needs_warm_up()
    });
    let warm_dates = if warms {
        super::matrix::warm_dates(input, document)?
    } else {
        Vec::new()
    };
    let mut named_vix = named_sources(input, wave.documents, origin, &run_dates);
    let sessions_per_year = run_dates
        .first()
        .zip(run_dates.last())
        .and_then(|(first, last)| sessions_per_year(run_dates.len(), *first, *last));
    let mut runners: Vec<Runner<'_>> = wave
        .documents
        .iter()
        .zip(&settings)
        .zip(&states)
        .map(|((document, settings), state)| Runner {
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
                sessions_per_year,
            }),
            market_rows: wave.market_rows,
            warm: warms.then_some(Warm {
                source: &warm_source,
                dates: &warm_dates,
            }),
        })
        .collect();
    let total = dates.len() as u32;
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
                    .next_day()
                    .ok_or_else(|| RunError::Archive(format!("the clock has no day {date}")))?;
                let vix_day = vix.next_sources(opened.as_ref().ok());
                let named: Vec<(String, VixDay)> = named_vix
                    .iter_mut()
                    .map(|(name, source)| (name.clone(), source.next_sources(opened.as_ref().ok())))
                    .collect();
                match opened {
                    Ok(day) => each(&mut runners, wave.threads, |runner| {
                        runner.note_named_vix(&named);
                        runner.day(Arc::clone(&day), vix_day.clone(), stop, final_day)
                    })?,
                    Err(ClockError::OverBudget { bytes, budget }) => {
                        return Err(RunError::OverBudget {
                            date: *date,
                            bytes,
                            budget,
                        });
                    }
                    Err(error) => {
                        let out = LeftOut::new(*date, DayStatus::NoData, error.to_string());
                        for runner in &mut runners {
                            runner.left_out(out.clone(), None, final_day);
                        }
                    }
                }
            }
        }
        if reported.is_none_or(|last| last.elapsed() >= PROGRESS_EVERY) {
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
    Ok(runners.into_iter().map(|runner| runner.out).collect())
}

impl Runner<'_> {
    fn with_state(&self, act: impl FnOnce(&mut Expressions)) {
        if let Some(day) = self.expressions {
            act(&mut day
                .state
                .lock()
                .unwrap_or_else(|poison| poison.into_inner()));
        }
    }

    fn note_named_vix(&self, named: &[(String, VixDay)]) {
        self.with_state(|state| state.set_named_vix(named.to_vec()));
    }

    fn left_out(&mut self, out: LeftOut, day: Option<IndexDay>, final_day: bool) {
        let date = out.date;
        self.day_ranges.push(None);
        self.with_state(Expressions::clear_previous);
        if let Some(held) = &mut self.held {
            self.out.events.push(held.gap(date));
            if final_day {
                let (trades, events) = held.end_gap(
                    super::matrix::name(self.document),
                    date,
                    self.out.trades.len() as u32 + 1,
                );
                self.out.trades.extend(trades);
                self.out.events.extend(events);
            }
        }
        let status = DayStatus::from_name(&out.status).unwrap_or(DayStatus::NoData);
        self.out.days.push(DailyRow {
            date,
            status,
            trades: 0,
            gross_pnl: None,
            spread_slippage: None,
            charges: None,
            net_pnl: None,
            max_open_profit: 0,
            max_open_loss: 0,
            max_profit_ts: None,
            max_loss_ts: None,
            dte_nearest: day
                .and_then(|day| day.dte())
                .and_then(|days| i16::try_from(days).ok()),
            weekday: DayOfWeek::of(date),
            first_entry_ts: None,
            vix_open: None,
            vix_entry: None,
            vix_close: None,
            regime_labels: BTreeMap::new(),
            spot_open: None,
            spot_close: None,
            gaps: 0,
            data_source: None,
        });
        self.out.left_out.push(out);
    }

    fn day(
        &mut self,
        day: Arc<SourceDays>,
        vix: VixDay,
        stop: &AtomicBool,
        final_day: bool,
    ) -> Result<(), RunError> {
        let input = self.input;
        let setup = DaySetup {
            document: self.document,
            registry: input.registry,
            tables: input.tables,
            brokerage: input.brokerage,
            model: input.fields.fill_model.per_second()?,
            in_run: self.in_run,
            risk_free_rates: self.risk_free_rates,
            prior_range: prior_range(self.document, &self.day_ranges),
            expressions: self.expressions,
            market_rows: self.market_rows,
        };
        let start = Start {
            first_fill: self.out.fills.len() as u32 + 1,
            first_trade: self.out.trades.len() as u32 + 1,
            realised_before: self.realised_before,
        };
        let mut run = DayRun::open_carried(
            &setup,
            day,
            vix,
            start,
            Arc::clone(&self.archived_dates),
            self.held.take(),
        )?;
        if let Some(warm) = self.warm.take() {
            let closes = |date: Date, _: &PriceSeries| session_close(&setup, date);
            let (view, strategy) = run.warm_view();
            strategy.warm_expressions(warm.source, warm.dates.to_vec(), view, closes);
        }
        let (outcome, held) = run.finish_session(stop, final_day)?;
        self.held = held;
        self.day_ranges.push(outcome.day_range);
        let rows = &mut self.out.rows;
        rows.sessions.extend(outcome.rows.sessions);
        rows.charges.extend(outcome.rows.charges);
        rows.brokerage.extend(outcome.rows.brokerage);
        rows.lot_sizes.extend(outcome.rows.lot_sizes);
        rows.risk_free_rates.extend(outcome.rows.risk_free_rates);
        self.out.unverified_rates |= outcome.unverified_rates;
        self.out.unknown_charges.extend(outcome.unknown_charges);
        self.realised_before = self
            .realised_before
            .zip(outcome.row.gross_pnl)
            .and_then(|(sum, day)| sum.checked_add(day));
        self.out.days.push(outcome.row);
        self.out.events.extend(outcome.events);
        self.out.fills.extend(outcome.fills);
        self.out.trades.extend(outcome.trades);
        self.out.path.extend(outcome.path);
        if self.keep_equity {
            self.out.equity.extend(outcome.equity);
        }
        Ok(())
    }
}
