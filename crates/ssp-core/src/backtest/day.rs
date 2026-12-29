use super::day_reads::{note_unread_chain, note_unread_volume};
use super::input::{AdminRows, RowsUsed, RunError};
use super::session::{DayWindow, exchange, window};
pub use super::state::{DayState, NewSince};
use super::unmarked::{DayPart, HeldOver, Marks};
use super::vix::VixDay;
use crate::archive::chain::day::DayColumns;
use crate::calendar::days::dte;
use crate::calendar::session_dte::{SESSION_DTE_UNKNOWN, session_dte};
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::Walked;
use crate::costs::brokerage::Plan;
use crate::costs::charges::Tables;
use crate::costs::day::DayCharges;
use crate::costs::freeze::Slicing;
use crate::costs::lots::{Lot, lot_size};
use crate::costs::ticks::SaleTicks;
use crate::instrument::InstrumentKey;
use crate::market_table::minutes::MinuteRow;
use crate::market_table::rows::MarketRow;
use crate::results::daily::DailyRow;
use crate::results::entry_iv::EntryIv;
use crate::results::equity::{EquityCurve, EquityPoint};
use crate::results::events::Event;
use crate::results::fills::{Fill, Side};
use crate::results::floors::FillFloor;
use crate::results::path::Stretch;
use crate::results::settings::Settings;
use crate::results::trades::Trade;
use crate::sim::book::Sim;
use crate::sim::cycle::Cycle;
use crate::sim::fill::Model;
use crate::sim::order::Context;
use crate::sim::proxy::{minute_proxy, spot_proxy};
use crate::sim::settle::{Counted, ProxySource};
use crate::sim::together::walk_together;
use crate::spec::breakout::DayRange;
use crate::spec::document::{Document, DteBasis};
use crate::spec::expressions::ExpressionDay;
use crate::spec::strategy::{DayRules, Moment, Strategy};
use crate::tables::RiskFreeRateRow;
use crate::view::wave_pricing::WavePricing;
use crate::view::{Holds, View};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy)]
pub struct DaySetup<'a> {
    pub document: &'a Document,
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
    pub ticks: Option<&'a SaleTicks>,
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
    pub key: InstrumentKey,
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
    pub floors: BTreeMap<u32, FillFloor>,
    pub entry_ivs: Vec<EntryIv>,
    pub brokerage_orders: BTreeMap<u32, Slicing>,
    pub session_dte: Option<i16>,
    pub cycle: Option<CycleOutcome>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CycleOutcome {
    pub cycle: Cycle,
    pub held: bool,
    pub charges: DayCharges,
    pub without: Option<DayPart>,
    pub left_out: Option<Cycle>,
    pub over: HeldOver,
}

#[derive(Debug)]
pub struct DayRun<'a, D = Arc<DayColumns>> {
    pub(super) day: D,
    pub(super) vix: VixDay,
    pub(super) window: DayWindow,
    pub(super) dte: Option<i16>,
    pub(super) session_dte: Option<i16>,
    pub(super) lot: Option<Lot>,
    pub(super) view: View<D>,
    pub(super) sim: Sim<'a>,
    pub(super) strategy: Strategy<'a>,
    pub(super) curve: EquityCurve,
    pub(super) realised_before: Option<i64>,
    pub(super) marks: Marks,
    pub(super) opening: Option<(u64, Option<i64>)>,
    pub(super) frames: (usize, usize),
    pub(super) seconds: Vec<u64>,
    next: usize,
    pub(super) closing: (Vec<u64>, usize),
    pub(super) taken: (usize, usize, usize),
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
                super::matrix::option_kind(document),
                expiry,
            )
        });
        let nearest = expiry.or_else(|| super::matrix::nearest_expiry(&day, document));
        let dte = nearest.and_then(|expiry| i16::try_from(dte(expiry, date)).ok());
        let sessions = nearest
            .filter(|_| document.dte_basis() == DteBasis::Session)
            .map(|expiry| session_dte(expiry, date, exchange, setup.tables.holidays));
        let counted = sessions
            .as_ref()
            .and_then(|sessions| sessions.as_ref().ok());
        let session_dte = counted.and_then(|days| i16::try_from(*days).ok());
        let rules = DayRules {
            document,
            date,
            dte,
            session_dte,
            nearest,
            lot,
            lot_sizes: setup.tables.lot_sizes,
            risk_free_rates: setup.risk_free_rates,
            prior_range: setup.prior_range,
            sessions: setup.tables.sessions,
            holidays: setup.tables.holidays,
            exchange,
            session_end: window.end,
            session_close: window.close_time,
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
        let closing = super::matrix::closing_seconds(&day, window);
        let after = seconds.len();
        let mut view = View::new(day.clone());
        view.share_pricing(setup.pricing.and_then(WavePricing::current));
        let strategy = Strategy::new(rules).with_holding_days(Arc::new(BTreeSet::from([date])));
        let mut strategy = match day.walked() {
            Some(walked) => walked_strategy(strategy, walked),
            None => strategy.with_decision_bars(),
        };
        strategy.open_expressions(&mut view);
        if let Some(Err(missing)) = &sessions {
            strategy.note(window.open, SESSION_DTE_UNKNOWN, missing.cause());
        }
        note_unread_volume(&mut strategy, &day, window.open);
        note_unread_chain(&mut strategy, &day, window.open);
        let sim = Sim::new(context, underlying, start.first_fill, start.first_trade)
            .with_ticks(setup.ticks);
        let last_second = window.close.saturating_sub(1);
        let sim = match day.walked() {
            Some(walked) => sim.with_step(walked.grid.point_seconds_at(last_second)),
            None => sim,
        };
        Ok(Self {
            view,
            sim,
            strategy,
            opening: vix.first_from(window.open),
            curve: EquityCurve::default(),
            realised_before: start.realised_before,
            marks: Marks::default(),
            frames: (0, after),
            seconds,
            next: 0,
            closing: (closing, 0),
            taken: (0, 0, 0),
            expiry_closed: false,
            levels: None,
            day,
            vix,
            window,
            dte,
            session_dte,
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
            walk_together(&mut self.view, &self.sim, t);
            let vix = self.vix.at_or_before(t);
            let vix_open = self
                .opening
                .filter(|(second, _)| *second <= t)
                .and_then(|(_, vix)| vix);
            let before = Moment {
                second: t,
                realised: self.sim.realised(),
                vix,
                vix_open,
                vix_second: self.vix.frame_at_or_before(t),
            };
            self.strategy.recheck(&self.view, &mut self.sim, before);
            let fills_before = self.sim.fill_count();
            self.sim.fill_pending(&self.view, t);
            let mark = self.mark_at(t, fills_before);
            let now = Moment {
                realised: mark.realised,
                ..before
            };
            self.strategy.step(&mut self.view, &mut self.sim, now);
            self.note_entry_ivs(fills_before, now);
            self.keep_levels(t, &mark);
        }
        if self.next >= self.frames.1 {
            self.step_closing(second, stop)?;
        }
        if self.sim.holds_expiring() && second >= self.window.close && !self.expiry_closed {
            if stop.load(Ordering::Relaxed) {
                return Err(RunError::Stopped);
            }
            let close = self.window.close;
            self.view.advance(close);
            let (samples, source) = self.settlement(close)?;
            let date = self.day.date();
            let times = (self.window.open, close, close);
            let proxy = match (self.day.walked(), self.day.built(), source) {
                (Some(_), Some(built), ProxySource::Chain) => {
                    let minutes = built.minute_spots.iter().copied();
                    let closes = |second| FrameGrid::MINUTE.closes(second);
                    minute_proxy(date, times, minutes, (closes, Counted::Minutes))
                }
                (Some(walked), _, _) => {
                    let closes = |second| walked.grid.closes(second);
                    let counted = match walked.grid.bar_seconds() > FrameGrid::MINUTE.bar_seconds()
                    {
                        true => Counted::Bars,
                        false => Counted::Minutes,
                    };
                    minute_proxy(date, times, samples, (closes, counted))
                }
                (None, _, _) => spot_proxy(date, self.window.open, close, close, samples),
            };
            if let Some(proxy) = proxy {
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
}

fn walked_strategy(strategy: Strategy<'_>, walked: Walked) -> Strategy<'_> {
    let on_frames = strategy
        .with_candle_frames(walked.grid)
        .with_entry_iv(walked.entry_iv);
    match walked.iv {
        Some(form) => on_frames.with_candle_iv(form),
        None => on_frames,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/day.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/expiry.rs"]
mod expiry_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/session_dte.rs"]
mod session_dte_tests;
