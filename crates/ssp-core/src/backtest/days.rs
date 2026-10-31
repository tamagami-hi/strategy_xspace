use super::day::{DayRun, DaySetup, Start};
use super::input::{DAY_BUDGET_BYTES, LeftOut, Progress, RowsUsed, RunError, RunInput};
use super::session::{RunDays, run_days, traded_underlying};
use super::vix::{VixDay, VixSource};
use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::chain::day::DayColumns;
use crate::calendar::days::IndexDay;
use crate::clock::{Clock, ClockError, DaySource};
use crate::results::daily::{DailyRow, DayStatus};
use crate::results::equity::EquityPoint;
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::results::settings::{DayOfWeek, Settings};
use crate::results::trades::Trade;
use crate::spec::document::Document;
use crate::spec::series::{ChainColumn, columns};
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
    out: Simulated,
    realised_before: Option<i64>,
}

pub fn simulate(
    input: &RunInput<'_>,
    document: &Document,
    in_run: Option<&Settings>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<Simulated, RunError> {
    let (underlying, _) = traded_underlying(document)?;
    let RunDays {
        dates,
        mut days,
        mut left_out,
    } = run_days(input, underlying)?;
    let run_dates: Vec<Date> = dates
        .iter()
        .copied()
        .filter(|date| !left_out.contains_key(date))
        .collect();
    let source = DaySource {
        archive: input.archive.to_path_buf(),
        underlying,
        columns: columns(document).into_iter().map(column_of).collect(),
        day_budget_bytes: DAY_BUDGET_BYTES,
    };
    let mut clock = Clock::new(source, run_dates.iter().copied());
    let origin = document
        .filters
        .vix
        .as_ref()
        .and_then(|vix| vix.origin.as_deref());
    let mut vix = VixSource::new(input.archive, underlying, origin, &run_dates);
    let mut runner = Runner {
        input,
        document,
        in_run,
        out: Simulated::default(),
        realised_before: Some(0),
    };
    let total = dates.len() as u32;
    let mut reported: Option<Instant> = None;
    for (done, date) in dates.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return Err(RunError::Stopped);
        }
        match left_out.remove(date) {
            Some(out) => runner.left_out(out, days.remove(date)),
            None => {
                let (_, opened) = clock
                    .next_day()
                    .ok_or_else(|| RunError::Archive(format!("the clock has no day {date}")))?;
                let vix_day = vix.next_day(opened.as_ref().ok());
                match opened {
                    Ok(day) => runner.day(day, vix_day, stop)?,
                    Err(ClockError::OverBudget { bytes, budget }) => {
                        return Err(RunError::OverBudget {
                            date: *date,
                            bytes,
                            budget,
                        });
                    }
                    Err(error) => runner.left_out(
                        LeftOut::new(*date, DayStatus::NoData, error.to_string()),
                        None,
                    ),
                }
            }
        }
        if reported.is_none_or(|last| last.elapsed() >= PROGRESS_EVERY) {
            reported = Some(Instant::now());
            let pnl_paise = runner
                .out
                .days
                .iter()
                .filter(|day| !day.status.is_gap())
                .try_fold(0i64, |sum, day| sum.checked_add(day.net_pnl?));
            progress(&Progress {
                days_done: done as u32 + 1,
                days_total: total,
                pnl_paise,
            });
        }
    }
    Ok(runner.out)
}

impl Runner<'_> {
    fn left_out(&mut self, out: LeftOut, day: Option<IndexDay>) {
        let date = out.date;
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
        day: Arc<DayColumns>,
        vix: VixDay,
        stop: &AtomicBool,
    ) -> Result<(), RunError> {
        let input = self.input;
        let setup = DaySetup {
            document: self.document,
            registry: input.registry,
            tables: input.tables,
            brokerage: input.brokerage,
            model: input.fields.fill_model.per_second()?,
            in_run: self.in_run,
        };
        let start = Start {
            first_fill: self.out.fills.len() as u32 + 1,
            first_trade: self.out.trades.len() as u32 + 1,
            realised_before: self.realised_before,
        };
        let outcome = DayRun::open(&setup, day, vix, start)?.finish(stop)?;
        let rows = &mut self.out.rows;
        rows.sessions.extend(outcome.rows.sessions);
        rows.charges.extend(outcome.rows.charges);
        rows.brokerage.extend(outcome.rows.brokerage);
        rows.lot_sizes.extend(outcome.rows.lot_sizes);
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
        self.out.equity.extend(outcome.equity);
        Ok(())
    }
}
