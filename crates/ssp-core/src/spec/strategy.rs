use super::books::{SideBook, side_risks};
use super::breakout::{BreakoutWatch, DayRange, RangeLevel};
use super::carry::Holding;
use super::conditions::ConditionDay;
use super::document::{Document, DteBasis, EntryTime, Leg, OverallRisk, ReentryKind, StrategyType};
use super::expressions::ExpressionDay;
use super::guard::Guard;
use super::overall::OverallGuard;
use super::recheck::Recheck;
use super::reentry::Armed;
use super::values::Clock;
use super::watch::BarWatch;
use crate::adjust::filters::{DayKeys, filtered_by};
use crate::calendar::session_dte::session_day;
use crate::candles::iv::{EntryIvForm, IvForm};
use crate::candles::path_day::FrameGrid;
use crate::clock::unix_second;
use crate::costs::lots::Lot;
use crate::exchange::Exchange;
use crate::greeks::{FramePricing, Unknown};
use crate::market_table::minutes::MinuteRow;
use crate::market_table::rows::MarketRow;
use crate::results::events::Event;
use crate::results::fills::FillReason;
use crate::results::settings::{DayOfWeek, Settings};
use crate::sim::book::Sim;
use crate::sim::quote::Instrument as Contract;
use crate::tables::{HolidayRow, LotSizeRow, RiskFreeRateRow, SessionRow};
use crate::view::{Holds, View};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::Arc;
use time::{Date, Duration, Time};

pub const ENTRY_AT_MAX_DELAY: u64 = 60;

#[derive(Debug, Clone, Copy)]
pub struct DayRules<'a> {
    pub document: &'a Document,
    pub date: Date,
    pub dte: Option<i16>,
    pub session_dte: Option<i16>,
    pub nearest: Option<Date>,
    pub lot: Option<Lot>,
    pub lot_sizes: &'a [LotSizeRow],
    pub risk_free_rates: &'a [RiskFreeRateRow],
    pub prior_range: DayRange,
    pub sessions: &'a [SessionRow],
    pub holidays: &'a [HolidayRow],
    pub exchange: Exchange,
    pub session_end: u64,
    pub session_close: Time,
    pub in_run: Option<&'a Settings>,
    pub session_open: u64,
    pub special_session: bool,
    pub expressions: Option<ExpressionDay<'a>>,
    pub market_rows: &'a [MarketRow],
    pub minute_rows: &'a [MinuteRow],
    pub entries_end: Option<u64>,
}

impl DayRules<'_> {
    pub fn chosen_dte(&self) -> Option<i16> {
        match self.document.dte_basis() {
            DteBasis::Calendar => self.dte,
            DteBasis::Session => self.session_dte,
        }
    }

    pub fn dte_day(&self, expiry: Date, dte: i16) -> Option<Date> {
        match self.document.dte_basis() {
            DteBasis::Calendar => expiry.checked_sub(Duration::days(i64::from(dte))),
            DteBasis::Session => session_day(expiry, dte, self.exchange, self.holidays),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Moment {
    pub second: u64,
    pub realised: Option<i64>,
    pub vix: Option<i64>,
    pub vix_open: Option<i64>,
    pub vix_second: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    pub events: Vec<Event>,
    pub filtered_by: Option<&'static str>,
    pub vix_entry: Option<i64>,
    pub risk_free_rate: Option<i64>,
    pub day_range: DayRange,
    pub regime_labels: BTreeMap<String, String>,
    pub before_restart: EnteredAt,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EnteredAt {
    pub entered: bool,
    pub vix: Option<i64>,
    pub regime_labels: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EntrySeconds {
    At(u64),
    Between(u64, u64),
}

#[derive(Debug, Clone, Default)]
pub(super) struct LegDay {
    pub(super) contract: Option<Contract>,
    pub(super) lot: Option<Lot>,
    pub(super) noted: Option<i64>,
    pub(super) first_fill: Option<i64>,
    pub(super) first_premium: Option<i128>,
    pub(super) entered: bool,
    pub(super) reentries: u32,
    pub(super) armed: Option<Armed>,
    pub(super) bar_seen: u64,
    pub(super) guard: Guard,
    pub(super) range_stop: Option<RangeLevel>,
    pub(super) resolved: Option<Arc<Leg>>,
    pub(super) recheck: Option<Recheck>,
}

#[derive(Debug)]
pub struct Strategy<'a> {
    pub(super) rules: DayRules<'a>,
    pub(super) entry: EntrySeconds,
    pub(super) exit: u64,
    pub(super) no_reentry_after: Option<u64>,
    pub(super) legs: Vec<LegDay>,
    pub(super) started: bool,
    pub(super) entered_any: bool,
    pub(super) closed_all: bool,
    pub(super) time_exited: bool,
    pub(super) aside: Option<&'static str>,
    pub(super) vix_entry: Option<i64>,
    pub(super) labels: BTreeMap<String, String>,
    pub(super) before_restart: EnteredAt,
    pub(super) events: Vec<Event>,
    pub(super) holding: Option<Holding>,
    pub(super) bars: BarWatch,
    pub(super) risk_free_rate: Cell<Option<i64>>,
    pub(super) frame_pricing: Cell<Option<(u64, Result<FramePricing, Unknown>)>>,
    pub(super) close_pricing: Cell<Option<(u64, Result<FramePricing, Unknown>)>>,
    pub(super) overall: OverallGuard,
    pub(super) overall_armed: Option<(ReentryKind, u64)>,
    pub(super) overall_reentries: u32,
    pub(super) breakout: BreakoutWatch,
    pub(super) condition_day: ConditionDay,
    pub(super) side_book: SideBook,
    pub(super) side_risks: Vec<Option<OverallRisk>>,
    pub(super) candle_frames: Option<FrameGrid>,
    pub(super) candle_iv: Option<IvForm>,
    pub(super) entry_iv: Option<EntryIvForm>,
    pub(super) decision_bars: Option<super::bar_decisions::BarDecisions>,
    pub(super) rate_unknown: Cell<bool>,
    pub(super) atm_spot: Option<i64>,
    pub(super) spot_reported: bool,
    pub(super) entry_spot: Option<String>,
    pub(super) risk_suspended: Option<u64>,
    pub(super) cycle_unjudged: bool,
    pub(super) unfilled: super::unfilled::Unfilled,
    pub(super) stale: super::stale::Stale,
}

impl<'a> Strategy<'a> {
    pub fn new(rules: DayRules<'a>) -> Self {
        let timing = &rules.document.timing;
        let second = |clock: Clock| unix_second(rules.date, clock.0);
        let literal = |clock: &super::values::ParamOr<Clock>| clock.literal().map(second);
        let entry = match &timing.entry {
            EntryTime::At(at) => EntrySeconds::At(literal(at).unwrap_or(rules.session_end)),
            EntryTime::Between([start, end]) => EntrySeconds::Between(
                literal(start).unwrap_or(rules.session_end),
                literal(end).unwrap_or(rules.session_end),
            ),
        };
        let last = rules.session_end.saturating_sub(1);
        let exit = timing.exit_time.as_ref().and_then(literal).map_or_else(
            || {
                if rules.document.strategy_type == StrategyType::Intraday {
                    last
                } else {
                    u64::MAX
                }
            },
            |exit| exit.min(last),
        );
        Self {
            entry,
            exit,
            no_reentry_after: timing.no_reentry_after.as_ref().and_then(literal),
            legs: vec![LegDay::default(); rules.document.every_leg().count()],
            rules,
            started: false,
            entered_any: false,
            closed_all: false,
            time_exited: false,
            aside: None,
            vix_entry: None,
            labels: BTreeMap::new(),
            before_restart: EnteredAt::default(),
            events: Vec::new(),
            holding: None,
            bars: BarWatch::default(),
            risk_free_rate: Cell::new(None),
            frame_pricing: Cell::new(None),
            close_pricing: Cell::new(None),
            overall: OverallGuard::default(),
            overall_armed: None,
            overall_reentries: 0,
            breakout: BreakoutWatch::default(),
            condition_day: ConditionDay::default(),
            side_book: SideBook::default(),
            side_risks: side_risks(rules.document),
            candle_frames: None,
            candle_iv: None,
            entry_iv: None,
            decision_bars: None,
            rate_unknown: Cell::new(false),
            atm_spot: None,
            spot_reported: false,
            entry_spot: None,
            risk_suspended: None,
            cycle_unjudged: false,
            unfilled: Default::default(),
            stale: Default::default(),
        }
    }

    pub fn step<D: Holds>(&mut self, view: &mut View<D>, sim: &mut Sim<'_>, now: Moment) {
        self.leave_bar_close();
        self.track_range(view, now.second);
        if !self.decides(view, now.second, now.vix_second) {
            return;
        }
        self.reach_bar_close(now.second);
        self.bars.step(now.second);
        self.check_source(view, now.second);
        let reported = self.spot_reported;
        self.restart_after_held_exit(sim);
        self.spot_reported = reported;
        self.note_first_fills(sim);
        self.cancel_unfilled(view, sim, now.second);
        self.evaluate(view, sim, now);
        self.report_unknown_rate(now.second);
        let acting = self.aside.is_none() && !self.time_exited;
        let holding = !sim.positions().is_empty() && !self.time_exited;
        if acting || holding {
            self.report_unread_spot(view, now.second);
            self.leg_risk(view, sim, now);
            self.overall_risk(view, sim, now);
            self.exit_conditions(view, sim, now);
        }
        if acting && now.second < self.exit {
            self.rearm_overall(sim, now);
        }
        let judged = self.judges_entries(now.second);
        if acting && judged && !self.closed_all && now.second < self.exit {
            self.reentries(view, sim, now);
            self.entries(view, sim, now);
        }
        if now.second >= self.exit {
            self.end_floor_waits(now.second, "exit");
            self.time_exited = true;
            sim.square_off(view, now.second, FillReason::TimeExit);
        }
    }

    pub fn finish<D: Holds>(
        mut self,
        view: &mut View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) -> Outcome {
        self.end_session(view, sim, now)
    }

    pub fn end_session<D: Holds>(
        &mut self,
        view: &mut View<D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) -> Outcome {
        if !self.started && self.entry_day() {
            self.missed();
        }
        self.exit_late(view, sim);
        self.end_floor_waits(now.second, "session_end");
        self.close_held_decisions(now.second);
        self.close_expressions(view, sim, now);
        self.note_crosses();
        let filtered_by = self.aside.or_else(|| {
            let settings = self.rules.in_run.filter(|_| !self.entered_any)?;
            filtered_by(settings, &self.keys(now, false))
        });
        self.spot_reported = false;
        self.entry_spot = None;
        Outcome {
            events: std::mem::take(&mut self.events),
            filtered_by,
            vix_entry: self.vix_entry,
            risk_free_rate: self.risk_free_rate.take(),
            day_range: self.breakout.own_range(),
            regime_labels: std::mem::take(&mut self.labels),
            before_restart: std::mem::take(&mut self.before_restart),
        }
    }

    pub fn exit_late<D: Holds>(&mut self, view: &mut View<D>, sim: &mut Sim<'_>) {
        if !self.time_exited && self.exit < self.rules.session_end {
            self.end_floor_waits(self.exit, "exit");
            view.advance(self.exit);
            sim.square_off(view, self.exit, FillReason::TimeExit);
            self.time_exited = true;
        }
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn rules_document(&self) -> &Document {
        self.rules.document
    }

    pub fn lot_rows(&self) -> BTreeMap<u16, i64> {
        self.legs
            .iter()
            .enumerate()
            .filter_map(|(index, leg)| leg.lot.map(|lot| (index as u16, lot.row)))
            .collect()
    }

    pub(super) fn keys(&self, now: Moment, entering: bool) -> DayKeys<'_> {
        DayKeys {
            date: self.rules.date,
            dte: self.rules.chosen_dte(),
            weekday: DayOfWeek::of(self.rules.date),
            entered: entering,
            vix_open: now.vix_open,
            vix_entry: if entering { now.vix } else { None },
            regime_labels: &self.labels,
            special: self.rules.special_session,
        }
    }

    pub fn note(&mut self, second: u64, kind: &str, detail: serde_json::Value) {
        self.event(second, kind, None, detail);
    }

    pub(super) fn event(
        &mut self,
        second: u64,
        kind: &str,
        leg: Option<usize>,
        detail: serde_json::Value,
    ) {
        self.events.push(Event {
            ts: (second * 1000) as i64,
            date: self.rules.date,
            kind: kind.to_string(),
            leg: leg.map(|leg| leg as u16),
            key: leg
                .and_then(|leg| self.legs[leg].contract.as_ref())
                .map(|contract| contract.key),
            detail: detail.to_string(),
        });
    }

    fn note_first_fills(&mut self, sim: &Sim<'_>) {
        self.note_book_trades(sim);
        let from = self.book_from();
        for (index, leg) in self.legs.iter_mut().enumerate() {
            let held = sim.position(index as u16);
            if let Some(position) = held.filter(|position| position.entry.fill_id >= from) {
                let money = i128::from(position.entry.fill_price) * i128::from(position.quantity);
                leg.first_fill.get_or_insert(position.entry.fill_price);
                leg.first_premium
                    .get_or_insert(-i128::from(position.direction()) * money);
            }
        }
    }

    pub(super) fn close_all(&mut self) {
        self.closed_all = true;
        for leg in &mut self.legs {
            leg.armed = None;
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/ohlc_entries.rs"]
mod ohlc_entry_tests;
