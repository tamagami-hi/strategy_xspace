use super::input::{AdminRows, RowsUsed, RunError};
use super::session::{DayWindow, traded_underlying, window};
pub use super::state::{DayState, NewSince};
use super::vix::VixDay;
use crate::archive::chain::day::DayColumns;
use crate::calendar::days::dte;
use crate::costs::brokerage::Plan;
use crate::costs::charges::Tables;
use crate::costs::lots::{Lot, lot_size};
use crate::registry::table::Registry;
use crate::results::daily::{DailyRow, DataSource, DayStatus};
use crate::results::equity::{EquityCurve, EquityPoint};
use crate::results::events::Event;
use crate::results::fills::{Fill, Side};
use crate::results::settings::{DayOfWeek, Settings};
use crate::results::trades::Trade;
use crate::sim::book::Sim;
use crate::sim::fill::Model;
use crate::sim::order::Context;
use crate::sim::settle::spot_proxy;
use crate::spec::document::Document;
use crate::spec::strategy::{DayRules, Moment, Strategy};
use crate::tables::InstrumentKind;
use crate::view::View;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy)]
pub struct DaySetup<'a> {
    pub document: &'a Document,
    pub registry: &'a Registry,
    pub tables: AdminRows<'a>,
    pub brokerage: Option<Plan<'a>>,
    pub model: Model,
    pub in_run: Option<&'a Settings>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Start {
    pub first_fill: u32,
    pub first_trade: u32,
    pub realised_before: Option<i64>,
}

impl Start {
    pub const DAY: Self = Self {
        first_fill: 1,
        first_trade: 1,
        realised_before: Some(0),
    };
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    pub leg: u16,
    pub security_id: u32,
    pub side: Side,
    pub quantity: i64,
    pub entry_paise: i64,
    pub ltp_paise: Option<i64>,
    pub pnl_paise: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayOutcome {
    pub row: DailyRow,
    pub fills: Vec<Fill>,
    pub trades: Vec<Trade>,
    pub events: Vec<Event>,
    pub equity: Vec<EquityPoint>,
    pub rows: RowsUsed,
    pub unverified_rates: bool,
    pub unknown_charges: BTreeSet<String>,
}

#[derive(Debug)]
pub struct DayRun<'a> {
    day: Arc<DayColumns>,
    vix: VixDay,
    window: DayWindow,
    dte: Option<i16>,
    lot: Option<Lot>,
    view: View<'a>,
    sim: Sim<'a>,
    strategy: Strategy<'a>,
    curve: EquityCurve,
    realised_before: Option<i64>,
    opening: Option<(u64, Option<i64>)>,
    frames: (usize, usize),
    next: usize,
    taken: (usize, usize, usize),
    expiry_closed: bool,
}

impl<'a> DayRun<'a> {
    pub fn open(
        setup: &DaySetup<'a>,
        day: Arc<DayColumns>,
        vix: VixDay,
        start: Start,
    ) -> Result<Self, RunError> {
        let document = setup.document;
        let (underlying, exchange) = traded_underlying(document)?;
        let date = day.date();
        let window = window(setup.tables.sessions, document, exchange, &day)?;
        let lot = lot_size(
            setup.tables.lot_sizes,
            underlying.name(),
            InstrumentKind::IndexOption,
            day.expiry_date(),
        );
        let dte = i16::try_from(dte(day.expiry_date(), date)).ok();
        let rules = DayRules {
            document,
            date,
            dte,
            lot,
            session_end: window.end,
            in_run: setup.in_run,
        };
        let context = Context {
            date,
            exchange,
            close_second: window.close,
            tables: Tables {
                charges: setup.tables.charges,
                plan: setup.brokerage,
            },
            model: setup.model,
        };
        let first = day.first_from(window.start);
        let after = day.first_from(window.end).max(first);
        Ok(Self {
            view: View::new(Arc::clone(&day), setup.registry),
            sim: Sim::new(
                context,
                underlying.name(),
                start.first_fill,
                start.first_trade,
            ),
            strategy: Strategy::new(rules),
            opening: vix.first_from(window.open),
            curve: EquityCurve::default(),
            realised_before: start.realised_before,
            frames: (first, after),
            next: first,
            taken: (0, 0, 0),
            expiry_closed: false,
            day,
            vix,
            window,
            dte,
            lot,
        })
    }

    pub fn step_to(&mut self, second: u64, stop: &AtomicBool) -> Result<(), RunError> {
        while self.next < self.frames.1 && self.day.second(self.next) <= second {
            if stop.load(Ordering::Relaxed) {
                return Err(RunError::Stopped);
            }
            let t = self.day.second(self.next);
            self.next += 1;
            self.view.advance(t);
            let fills_before = self.sim.fill_count();
            self.sim.fill_pending(&self.view, t);
            let mark = self.sim.mark(&self.view, t);
            let realised = self
                .realised_before
                .zip(mark.realised)
                .and_then(|(before, now)| before.checked_add(now));
            if let (Some(realised), Some(unrealised)) = (realised, mark.unrealised) {
                let point = EquityPoint {
                    ts: (t * 1000) as i64,
                    date: self.day.date(),
                    realised,
                    unrealised,
                    equity: realised.saturating_add(unrealised),
                    open_positions: mark.open_positions,
                };
                self.curve.push(point, self.sim.fill_count() > fills_before);
            }
            let now = Moment {
                second: t,
                realised: mark.realised,
                vix: self.vix.at_or_before(t),
                vix_open: self
                    .opening
                    .filter(|(second, _)| *second <= t)
                    .and_then(|(_, vix)| vix),
            };
            self.strategy.step(&self.view, &mut self.sim, now);
        }
        if self.day.expiry_date() == self.day.date()
            && second >= self.window.close
            && !self.expiry_closed
        {
            if stop.load(Ordering::Relaxed) {
                return Err(RunError::Stopped);
            }
            let close = self.window.close;
            self.view.advance(close);
            let samples = self
                .view
                .captured()
                .map(|frame| (frame.second(), frame.spot()));
            if let Some(proxy) =
                spot_proxy(self.day.date(), self.window.open, close, close, samples)
            {
                let settled = self.sim.settle_expiry(close, &proxy, None);
                let mark = self.sim.mark(&self.view, close);
                let realised = self
                    .realised_before
                    .zip(mark.realised)
                    .and_then(|(before, now)| before.checked_add(now));
                if settled > 0
                    && let (Some(realised), Some(unrealised)) = (realised, mark.unrealised)
                {
                    self.curve.push(
                        EquityPoint {
                            ts: (close * 1000) as i64,
                            date: self.day.date(),
                            realised,
                            unrealised,
                            equity: realised.saturating_add(unrealised),
                            open_positions: mark.open_positions,
                        },
                        true,
                    );
                }
            }
            self.expiry_closed = true;
        }
        Ok(())
    }

    pub fn state(&self) -> DayState {
        let mut positions: Vec<Held> = self
            .sim
            .positions()
            .iter()
            .map(|position| {
                let ltp = position.last_ltp.map(|(_, ltp)| ltp);
                Held {
                    leg: position.leg,
                    security_id: position.instrument.security_id,
                    side: position.side,
                    quantity: position.quantity,
                    entry_paise: position.entry.fill_price,
                    ltp_paise: ltp,
                    pnl_paise: ltp.and_then(|ltp| position.pnl_at(ltp)),
                }
            })
            .collect();
        positions.sort_by_key(|held| held.leg);
        let unrealised = positions
            .iter()
            .try_fold(0i64, |sum, held| sum.checked_add(held.pnl_paise?));
        DayState {
            second: self.view.now(),
            positions,
            realised: self.sim.realised(),
            unrealised,
            charges: self.sim.charges_paise(),
            slippage: self.sim.spread_slippage(),
        }
    }

    pub fn take_new(&mut self) -> NewSince {
        let (fills, orders, decisions) = self.taken;
        let mut events: Vec<Event> = self.sim.events()[orders..]
            .iter()
            .chain(&self.strategy.events()[decisions..])
            .cloned()
            .collect();
        events.sort_by_key(|event| event.ts);
        let new = NewSince {
            fills: self.sim.fills()[fills..].to_vec(),
            events,
        };
        self.taken = (
            self.sim.fills().len(),
            self.sim.events().len(),
            self.strategy.events().len(),
        );
        new
    }

    pub fn finish(mut self, stop: &AtomicBool) -> Result<DayOutcome, RunError> {
        self.step_to(u64::MAX, stop)?;
        let DayRun {
            day,
            vix,
            window,
            dte,
            lot,
            mut view,
            mut sim,
            strategy,
            curve,
            opening,
            frames: (first, after),
            ..
        } = self;
        let date = day.date();
        let vix_open = opening.and_then(|(_, vix)| vix);
        let last = Moment {
            second: window.end,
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
        let row = DailyRow {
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
            vix_close: vix.last_before(window.close),
            regime_labels: BTreeMap::new(),
            spot_open: spot(Some(day.first_from(window.open))),
            spot_close: spot(day.first_from(window.close).checked_sub(1)),
            gaps: i32::try_from(window.end.saturating_sub(window.start)).unwrap_or(i32::MAX)
                - (after - first) as i32,
            data_source: Some(DataSource::Archive),
        };
        let mut rows = RowsUsed::default();
        rows.sessions.insert(window.session);
        rows.charges.extend(totals.charge_rows.iter().copied());
        rows.brokerage.extend(totals.brokerage_rows.iter().copied());
        if let Some(lot) = lot.filter(|_| !result.fills.is_empty()) {
            rows.lot_sizes.insert(lot.row);
        }
        let unverified_rates = totals.unverified_rates;
        let unknown_charges = totals
            .unknown_charges
            .iter()
            .map(|name| name.to_string())
            .collect();
        let mut events = result.events;
        events.extend(outcome.events);
        events.sort_by_key(|event| event.ts);
        Ok(DayOutcome {
            row,
            fills: result.fills,
            trades: result.trades,
            events,
            equity: curve.finish(),
            rows,
            unverified_rates,
            unknown_charges,
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/day.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/expiry.rs"]
mod expiry_tests;
