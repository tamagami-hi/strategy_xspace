use super::input::{DAY_BUDGET_BYTES, LeftOut, Progress, RowsUsed, RunError, RunInput};
use super::session::{DayWindow, RunDays, run_days, traded_underlying, window};
use super::vix::{VixDay, VixSource};
use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::calendar::days::{IndexDay, dte};
use crate::clock::{Clock, ClockError, DaySource};
use crate::costs::charges::Tables;
use crate::costs::lots::lot_size;
use crate::exchange::Exchange;
use crate::results::daily::{DailyRow, DataSource, DayStatus};
use crate::results::equity::{EquityCurve, EquityPoint};
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::results::settings::{DayOfWeek, Settings};
use crate::results::trades::Trade;
use crate::sim::book::Sim;
use crate::sim::order::Context;
use crate::spec::document::Document;
use crate::spec::series::{ChainColumn, columns};
use crate::spec::strategy::{DayRules, Moment, Strategy};
use crate::tables::InstrumentKind;
use crate::view::View;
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
    underlying: Underlying,
    exchange: Exchange,
    out: Simulated,
    curve: EquityCurve,
    realised_before: Option<i64>,
}

pub fn simulate(
    input: &RunInput<'_>,
    document: &Document,
    in_run: Option<&Settings>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<Simulated, RunError> {
    let (underlying, exchange) = traded_underlying(document)?;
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
        underlying,
        exchange,
        out: Simulated::default(),
        curve: EquityCurve::default(),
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
                    Ok(day) => runner.day(*date, day, &vix_day, stop)?,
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
    let Runner { mut out, curve, .. } = runner;
    out.equity = curve.finish();
    Ok(out)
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
        date: Date,
        day: Arc<DayColumns>,
        vix: &VixDay,
        stop: &AtomicBool,
    ) -> Result<(), RunError> {
        let input = self.input;
        let shape = window(input, self.document, self.exchange, &day)?;
        let DayWindow {
            session,
            open,
            close,
            start,
            end,
        } = shape;
        let lot = lot_size(
            input.tables.lot_sizes,
            self.underlying.name(),
            InstrumentKind::IndexOption,
            day.expiry_date(),
        );
        let dte = i16::try_from(dte(day.expiry_date(), date)).ok();
        let rules = DayRules {
            document: self.document,
            date,
            dte,
            lot,
            session_end: end,
            in_run: self.in_run,
        };
        let mut strategy = Strategy::new(rules);
        let mut view = View::new(Arc::clone(&day), input.registry);
        let context = Context {
            date,
            exchange: self.exchange,
            close_second: close,
            tables: Tables {
                charges: input.tables.charges,
                plan: input.brokerage,
            },
            model: input.fields.fill_model.per_second()?,
        };
        let next_fill = self.out.fills.len() as u32 + 1;
        let next_trade = self.out.trades.len() as u32 + 1;
        let mut sim = Sim::new(context, self.underlying.name(), next_fill, next_trade);
        let opening = vix.first_from(open);
        let vix_open = opening.and_then(|(_, vix)| vix);
        let (first, after) = (
            day.first_from(start),
            day.first_from(end).max(day.first_from(start)),
        );
        for frame in first..after {
            if stop.load(Ordering::Relaxed) {
                return Err(RunError::Stopped);
            }
            let t = day.second(frame);
            view.advance(t);
            let fills_before = sim.fill_count();
            sim.fill_pending(&view, t);
            let mark = sim.mark(&view, t);
            let realised = self
                .realised_before
                .zip(mark.realised)
                .and_then(|(before, now)| before.checked_add(now));
            if let (Some(realised), Some(unrealised)) = (realised, mark.unrealised) {
                let point = EquityPoint {
                    ts: (t * 1000) as i64,
                    date,
                    realised,
                    unrealised,
                    equity: realised.saturating_add(unrealised),
                    open_positions: mark.open_positions,
                };
                self.curve.push(point, sim.fill_count() > fills_before);
            }
            let now = Moment {
                second: t,
                realised: mark.realised,
                vix: vix.at_or_before(t),
                vix_open: opening
                    .filter(|(second, _)| *second <= t)
                    .and_then(|(_, vix)| vix),
            };
            strategy.step(&view, &mut sim, now);
        }
        let last = Moment {
            second: end,
            realised: None,
            vix: None,
            vix_open,
        };
        let outcome = strategy.finish(&mut view, &mut sim, last);
        let result = sim.close_day();
        let totals = &result.totals;
        let status = match (outcome.filtered_by, totals.trades) {
            (Some(_), _) => DayStatus::Filtered,
            (None, 0) => DayStatus::NoTrade,
            (None, _) => DayStatus::Traded,
        };
        let spot = |frame: Option<usize>| {
            frame
                .filter(|frame| *frame < day.len())
                .and_then(|frame| day.spot(frame))
        };
        self.out.days.push(DailyRow {
            date,
            status,
            trades: totals.trades,
            gross_pnl: totals.gross_pnl,
            spread_slippage: totals.spread_slippage,
            charges: totals.charges,
            net_pnl: totals.net_pnl,
            max_open_profit: totals.max_open_profit,
            max_open_loss: totals.max_open_loss,
            max_profit_ts: totals.max_profit_ts,
            max_loss_ts: totals.max_loss_ts,
            dte_nearest: dte,
            weekday: DayOfWeek::of(date),
            first_entry_ts: totals.first_entry_ts,
            vix_open,
            vix_entry: outcome.vix_entry,
            vix_close: vix.last_before(close),
            regime_labels: BTreeMap::new(),
            spot_open: spot(Some(day.first_from(open))),
            spot_close: spot(day.first_from(close).checked_sub(1)),
            gaps: i32::try_from(end.saturating_sub(start)).unwrap_or(i32::MAX)
                - (after - first) as i32,
            data_source: Some(DataSource::Archive),
        });
        let rows = &mut self.out.rows;
        rows.sessions.insert(session);
        rows.charges.extend(totals.charge_rows.iter().copied());
        rows.brokerage.extend(totals.brokerage_rows.iter().copied());
        if let Some(lot) = lot.filter(|_| !result.fills.is_empty()) {
            rows.lot_sizes.insert(lot.row);
        }
        self.out.unverified_rates |= totals.unverified_rates;
        self.out
            .unknown_charges
            .extend(totals.unknown_charges.iter().map(|name| name.to_string()));
        self.realised_before = self
            .realised_before
            .zip(totals.gross_pnl)
            .and_then(|(sum, day)| sum.checked_add(day));
        let mut events = result.events;
        events.extend(outcome.events);
        events.sort_by_key(|event| event.ts);
        self.out.events.extend(events);
        self.out.fills.extend(result.fills);
        self.out.trades.extend(result.trades);
        Ok(())
    }
}
