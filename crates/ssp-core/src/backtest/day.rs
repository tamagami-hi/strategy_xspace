use super::input::{AdminRows, RowsUsed, RunError};
use super::prior::NOT_BACKTESTABLE;
use super::session::{DayWindow, exchange, window};
pub use super::state::{DayState, NewSince};
use super::vix::VixDay;
use crate::adjust::slippage::{Percentage, pct_cost_paise};
use crate::adjust::view::base_settings;
use crate::archive::chain::day::DayColumns;
use crate::calendar::days::dte;
use crate::catalogue::object::Reason;
use crate::costs::brokerage::Plan;
use crate::costs::charges::Tables;
use crate::costs::lots::{Lot, lot_size};
use crate::registry::market::MarketRow;
use crate::registry::minutes::MinuteRow;
use crate::registry::table::Registry;
use crate::results::daily::DailyRow;
use crate::results::equity::{EquityCurve, EquityPoint};
use crate::results::events::Event;
use crate::results::fills::{Fill, Side};
use crate::results::path::Stretch;
use crate::results::settings::Settings;
use crate::results::trades::Trade;
use crate::sim::book::Sim;
use crate::sim::fill::Model;
use crate::sim::order::Context;
use crate::sim::settle::spot_proxy;
use crate::spec::breakout::DayRange;
use crate::spec::document::Document;
use crate::spec::expressions::ExpressionDay;
use crate::spec::strategy::{DayRules, Moment, Strategy};
use crate::tables::{InstrumentKind, RiskFreeRateRow};
use crate::view::wave_pricing::WavePricing;
use crate::view::{Holds, View};
use serde_json::json;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use time::Date;

#[derive(Debug, Clone, Copy)]
pub struct DaySetup<'a> {
    pub document: &'a Document,
    pub registry: &'a Registry,
    pub tables: AdminRows<'a>,
    pub brokerage: Option<Plan<'a>>,
    pub model: Model,
    pub in_run: Option<&'a Settings>,
    pub risk_free_rates: &'a [RiskFreeRateRow],
    pub prior_range: DayRange,
    pub expressions: Option<ExpressionDay<'a>>,
    pub market_rows: &'a [MarketRow],
    pub minute_rows: &'a [MinuteRow],
    pub entries_end: Option<u64>,
    pub pricing: Option<&'a WavePricing>,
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
    pub path: Vec<Stretch>,
    pub rows: RowsUsed,
    pub unverified_rates: bool,
    pub unknown_charges: BTreeSet<String>,
    pub day_range: DayRange,
}

#[derive(Debug)]
pub struct DayRun<'a, D = Arc<DayColumns>> {
    pub(super) day: D,
    pub(super) vix: VixDay,
    pub(super) window: DayWindow,
    pub(super) dte: Option<i16>,
    pub(super) lot: Option<Lot>,
    pub(super) view: View<'a, D>,
    pub(super) sim: Sim<'a>,
    pub(super) strategy: Strategy<'a>,
    pub(super) curve: EquityCurve,
    pub(super) realised_before: Option<i64>,
    pub(super) opening: Option<(u64, Option<i64>)>,
    pub(super) frames: (usize, usize),
    pub(super) seconds: Vec<u64>,
    next: usize,
    taken: (usize, usize, usize),
    expiry_closed: bool,
    pub(super) levels: Option<super::level_book::LevelBook>,
}

impl<'a, D: Holds + Clone> DayRun<'a, D> {
    pub fn open(setup: &DaySetup<'a>, day: D, vix: VixDay, start: Start) -> Result<Self, RunError> {
        let document = setup.document;
        let underlying = super::matrix::name(document);
        let exchange = exchange(document)?;
        let kind = super::matrix::session_kind(document)?;
        let date = day.date();
        let options = super::matrix::trades_options(document);
        let expiry = options
            .then(|| day.chain().map(DayColumns::expiry_date))
            .flatten();
        let closing =
            expiry.or_else(|| super::matrix::expiring_today(&day, document).then_some(date));
        let window = window(
            setup.tables.sessions,
            document,
            exchange,
            date,
            kind,
            closing,
        )?;
        let lot = expiry.and_then(|expiry| {
            lot_size(
                setup.tables.lot_sizes,
                underlying,
                InstrumentKind::IndexOption,
                expiry,
            )
        });
        let nearest = expiry.or_else(|| super::matrix::nearest_expiry(&day, document));
        let dte = nearest.and_then(|expiry| i16::try_from(dte(expiry, date)).ok());
        let rules = DayRules {
            document,
            date,
            dte,
            nearest,
            lot,
            lot_sizes: setup.tables.lot_sizes,
            risk_free_rates: setup.risk_free_rates,
            prior_range: setup.prior_range,
            sessions: setup.tables.sessions,
            session_end: window.end,
            session_close: window.close_time,
            registry: setup.registry,
            in_run: setup.in_run,
            session_open: window.open,
            special_session: window.special,
            expressions: setup.expressions,
            market_rows: setup.market_rows,
            minute_rows: setup.minute_rows,
            entries_end: setup.entries_end,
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
        let seconds = super::matrix::seconds(&day, window);
        let after = seconds.len();
        let mut view = View::new(day.clone(), setup.registry);
        view.share_pricing(setup.pricing.and_then(WavePricing::current));
        let mut strategy = Strategy::new(rules).with_holding_days(Arc::new(BTreeSet::from([date])));
        strategy.open_expressions(&mut view);
        Ok(Self {
            view,
            sim: Sim::new(context, underlying, start.first_fill, start.first_trade),
            strategy,
            opening: vix.first_from(window.open),
            curve: EquityCurve::default(),
            realised_before: start.realised_before,
            frames: (0, after),
            seconds,
            next: 0,
            taken: (0, 0, 0),
            expiry_closed: false,
            levels: None,
            day,
            vix,
            window,
            dte,
            lot,
        })
    }

    pub fn step_to(&mut self, second: u64, stop: &AtomicBool) -> Result<(), RunError> {
        while self.next < self.frames.1 && self.seconds[self.next] <= second {
            if stop.load(Ordering::Relaxed) {
                return Err(RunError::Stopped);
            }
            let t = self.seconds[self.next];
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
            self.strategy.step(&mut self.view, &mut self.sim, now);
            self.keep_levels(t, &mark);
        }
        if self.sim.holds_expiring() && second >= self.window.close && !self.expiry_closed {
            if stop.load(Ordering::Relaxed) {
                return Err(RunError::Stopped);
            }
            let close = self.window.close;
            self.view.advance(close);
            let document = self.strategy.rules_document();
            let (samples, source) =
                super::matrix::settlement_spots(&self.view, &self.day, document);
            if let Some(proxy) =
                spot_proxy(self.day.date(), self.window.open, close, close, samples)
            {
                let settled = self.sim.settle_expiry(close, &proxy.from_source(source));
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

    pub fn warm_view(&mut self) -> (&mut View<'a, D>, &mut Strategy<'a>) {
        (&mut self.view, &mut self.strategy)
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
            pct_slippage: self.pct_slippage(),
        }
    }

    pub fn closed(&self) -> &[Trade] {
        self.sim.closed()
    }

    pub fn trades_so_far(&self) -> Vec<Trade> {
        self.sim.trades_so_far()
    }

    fn pct_slippage(&self) -> Option<i64> {
        let settings = base_settings(self.strategy.rules_document());
        let percentage = Percentage {
            ppb: settings.slippage_pct_ppb?,
            scope: settings.slippage_scope,
        };
        pct_cost_paise(self.sim.fills(), percentage)
    }

    pub fn note_refused(&mut self, refused: &[(Date, Vec<Reason>)]) {
        for (date, reasons) in refused {
            let detail = json!({ "date": date.to_string(), "reasons": reasons });
            self.strategy
                .note(self.window.open, NOT_BACKTESTABLE, detail);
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
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/day.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/expiry.rs"]
mod expiry_tests;
