use super::events::{Mark, Readings, RuleEvent};
use super::market::{Asked, Point, RuleMarket};
use super::{Act, Pending, RuleSet};
use crate::replay::book::{ExitReason, Leg, ManualBook};
use crate::replay::payoff::open_lots_at;
use ssp_core::results::fills::Side;
use ssp_core::spec::document::{Action, LegRisk, Reentry, ReentryKind, ReentryOn};
use ssp_core::spec::guard::{Breach, Entered, Guard};
use ssp_core::spec::levels::{
    Bound, action_of, bullish, came_back, scaled_level, underlying_level,
};
use ssp_core::spec::values::Span;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Holding(u16),
    Exiting,
    Waiting { kind: ReentryKind, from: u64 },
    Entering,
    Done,
}

#[derive(Debug, Clone)]
pub(super) struct Chain {
    pub(super) root: u16,
    pub(super) phase: Phase,
    pub(super) reentries: u32,
    guard: Guard,
    closes: [Guard; 2],
    followed: Option<(u16, usize)>,
    pub(super) readings: BTreeMap<u16, Readings>,
    pub(super) marks: Vec<Mark>,
    pub(super) events: Vec<RuleEvent>,
}

fn stop_only(risk: &LegRisk) -> LegRisk {
    LegRisk {
        target: None,
        ..risk.clone()
    }
}

fn target_only(risk: &LegRisk) -> LegRisk {
    LegRisk {
        stop_loss: None,
        trailing: None,
        timed_trailing: None,
        lock_and_trail: None,
        ..risk.clone()
    }
}

fn is_put(leg: &Leg) -> bool {
    leg.instrument.kind() == "PE"
}

fn trailing_from(risk: &LegRisk, entered: u64, second: u64) -> bool {
    let wait = risk.timed_trailing.as_ref();
    wait.and_then(|timed| timed.start_after.literal())
        .is_none_or(|Span(wait)| second.saturating_sub(entered) >= wait)
}

fn reason_of(breach: Breach) -> ExitReason {
    match breach {
        Breach::Stop { moved: false, .. } => ExitReason::Stop,
        Breach::Stop { moved: true, .. } => ExitReason::Trail,
        Breach::Target { .. } => ExitReason::Target,
    }
}

fn judged(guard: &mut Guard, risk: &LegRisk, point: &Point, trailing: bool) -> Option<Breach> {
    match point.premium {
        Some(premium) => guard.judge(risk, point.beside.with(premium), trailing),
        None => guard.judge_unpriced(risk, point.beside.spot, trailing),
    }
}

fn answers(on: ReentryOn, reason: ExitReason) -> bool {
    matches!(
        (on, reason),
        (ReentryOn::Both, _)
            | (ReentryOn::StopLoss, ExitReason::Stop | ExitReason::Trail)
            | (ReentryOn::Target, ExitReason::Target)
    )
}

fn waits_for_price(kind: ReentryKind) -> bool {
    matches!(kind, ReentryKind::ReCost | ReentryKind::ReCostReverse)
}

pub(super) fn entered_of(leg: &Leg, risk: &LegRisk, market: &dyn RuleMarket, key: u32) -> Entered {
    let action = action_of(leg.side);
    let spot = risk
        .reads_underlying()
        .then(|| market.spot_at(leg.entry_second))
        .flatten();
    Entered {
        fill: key,
        action,
        premium: leg.entry_paise,
        spot,
        bullish: bullish(is_put(leg), action),
    }
}

pub(super) fn targets(risk: &LegRisk, entered: &Entered) -> (Option<i128>, Option<i128>) {
    let target = risk.target.as_ref();
    let premium = target
        .and_then(|level| scaled_level(level, Bound::Target, entered.action, entered.premium));
    let on_spot = target
        .zip(entered.spot)
        .and_then(|(level, spot)| underlying_level(level, Bound::Target, entered.bullish, spot));
    (premium, on_spot)
}

pub(super) fn side_of_action(action: Action) -> Side {
    match action {
        Action::Buy => Side::Buy,
        Action::Sell => Side::Sell,
    }
}

impl Chain {
    pub(super) fn new(root: u16) -> Self {
        Self {
            root,
            phase: Phase::Holding(root),
            reentries: 0,
            guard: Guard::default(),
            closes: [Guard::default(), Guard::default()],
            followed: None,
            readings: BTreeMap::new(),
            marks: Vec::new(),
            events: Vec::new(),
        }
    }

    pub(super) fn judge(
        &mut self,
        book: &ManualBook,
        version: (usize, &RuleSet),
        market: &dyn RuleMarket,
        second: u64,
    ) -> Option<Pending> {
        match self.phase {
            Phase::Holding(id) => self.hold(book, id, version, market, second),
            Phase::Waiting { kind, from } if second > from => {
                self.wait(book, kind, &version.1.rules.risk, market, second)
            }
            _ => None,
        }
    }

    fn follow(
        &mut self,
        leg: &Leg,
        version: (usize, &RuleSet),
        market: &dyn RuleMarket,
        second: u64,
    ) {
        let key = (leg.id, version.0);
        if self.followed == Some(key) {
            return;
        }
        let risk = &version.1.rules.risk;
        let fill = (u32::from(leg.id) << 16) | (version.0 as u32 & 0xFFFF);
        let entered = entered_of(leg, risk, market, fill);
        self.guard = Guard::default();
        self.guard.follow(entered, risk);
        self.closes = [Guard::default(), Guard::default()];
        self.closes[0].follow(entered, &stop_only(risk));
        self.closes[1].follow(entered, &target_only(risk));
        self.followed = Some(key);
        let (stop, spot_stop) = self.guard.stops();
        let (target, spot_target) = targets(risk, &entered);
        self.marks.push(Mark {
            second,
            leg: Some(leg.id),
            stop,
            spot_stop,
            target,
            spot_target,
            waiting: None,
        });
    }

    fn mark_stops(&mut self, second: u64) {
        let (stop, spot_stop) = self.guard.stops();
        let Some(last) = self.marks.last().copied() else {
            return;
        };
        if (last.stop, last.spot_stop) != (stop, spot_stop) {
            self.marks.push(Mark {
                second,
                stop,
                spot_stop,
                ..last
            });
        }
    }

    fn hold(
        &mut self,
        book: &ManualBook,
        id: u16,
        version: (usize, &RuleSet),
        market: &dyn RuleMarket,
        second: u64,
    ) -> Option<Pending> {
        let Some(leg) = book.leg(id) else {
            self.phase = Phase::Done;
            return None;
        };
        if open_lots_at(leg, second) == 0 {
            self.phase = Phase::Done;
            return None;
        }
        if second <= leg.entry_second {
            return None;
        }
        self.follow(leg, version, market, second);
        let risk = &version.1.rules.risk;
        let action = action_of(leg.side);
        let asked = Asked {
            instrument: &leg.instrument,
            side: leg.side,
            check_on: risk.check_on,
            spot: risk.reads_underlying(),
            delta: risk.reads_delta(),
            bullish: bullish(is_put(leg), action),
        };
        let walk = market.walk(&asked, second);
        let trailing = trailing_from(risk, leg.entry_second, second);
        let guard = &mut self.guard;
        let found = walk
            .acting
            .iter()
            .find_map(|point| Some((judged(guard, risk, point, trailing)?, point)));
        if let Some(close) = walk.close {
            self.judge_close(leg.id, risk, close, trailing, second);
        }
        self.mark_stops(second);
        let (breach, point) = found?;
        let reason = reason_of(breach);
        let readings = self.readings.entry(leg.id).or_default();
        readings.candles = walk.close.is_some();
        match breach {
            Breach::Stop { .. } => readings.acted.stop = Some(second),
            Breach::Target { .. } => readings.acted.target = Some(second),
        }
        self.phase = Phase::Exiting;
        let awaits = point.premium.is_none() && market.fill(&leg.instrument, second).is_err();
        if awaits {
            self.events.push(RuleEvent::Awaits {
                second,
                leg: id,
                reason,
                spot_paise: point.beside.spot,
            });
        }
        Some(Pending {
            root: self.root,
            at: second + 1,
            act: Act::Exit { leg: id, reason },
            awaits_under: awaits.then_some(version.0),
        })
    }

    fn judge_close(&mut self, leg: u16, risk: &LegRisk, close: Point, trailing: bool, second: u64) {
        let readings = self.readings.entry(leg).or_default();
        readings.candles = true;
        if readings.close.stop.is_none()
            && judged(&mut self.closes[0], &stop_only(risk), &close, trailing).is_some()
        {
            readings.close.stop = Some(second);
        }
        if readings.close.target.is_none()
            && judged(&mut self.closes[1], &target_only(risk), &close, false).is_some()
        {
            readings.close.target = Some(second);
        }
    }

    fn wait(
        &mut self,
        book: &ManualBook,
        kind: ReentryKind,
        risk: &LegRisk,
        market: &dyn RuleMarket,
        second: u64,
    ) -> Option<Pending> {
        let root = book.leg(self.root)?;
        let action = action_of(root.side);
        let asked = Asked {
            instrument: &root.instrument,
            side: root.side,
            check_on: risk.check_on,
            spot: false,
            delta: false,
            bullish: bullish(is_put(root), action),
        };
        let walk = market.walk(&asked, second);
        let back = walk
            .acting
            .iter()
            .filter_map(|point| point.premium)
            .any(|premium| came_back(action, premium, root.entry_paise));
        if !back {
            return None;
        }
        self.phase = Phase::Entering;
        Some(self.enter_at(root, kind, second + 1))
    }

    fn enter_at(&self, root: &Leg, kind: ReentryKind, at: u64) -> Pending {
        let side = match kind.reverses() {
            true => side_of_action(action_of(root.side).opposite()),
            false => root.side,
        };
        Pending {
            root: self.root,
            at,
            act: Act::Enter { side },
            awaits_under: None,
        }
    }

    pub(super) fn exited(
        &mut self,
        root: &Leg,
        event: RuleEvent,
        reentry: Option<&Reentry>,
    ) -> Option<Pending> {
        let (second, reason) = match &event {
            RuleEvent::Exit { second, reason, .. } => (*second, *reason),
            _ => return None,
        };
        self.events.push(event);
        let allowed = reentry.filter(|reentry| {
            let most = reentry.max_count.literal().unwrap_or(0);
            answers(reentry.on, reason) && self.reentries < most
        });
        let Some(reentry) = allowed else {
            self.phase = Phase::Done;
            self.mark_waiting(second, None);
            return None;
        };
        self.mark_waiting(second, Some(reentry.kind));
        if waits_for_price(reentry.kind) {
            self.phase = Phase::Waiting {
                kind: reentry.kind,
                from: second,
            };
            return None;
        }
        self.phase = Phase::Entering;
        Some(self.enter_at(root, reentry.kind, second + 1))
    }

    fn mark_waiting(&mut self, second: u64, waiting: Option<ReentryKind>) {
        self.marks.push(Mark {
            second,
            leg: None,
            stop: None,
            spot_stop: None,
            target: None,
            spot_target: None,
            waiting,
        });
    }

    pub(super) fn entered(&mut self, event: RuleEvent) {
        if let RuleEvent::Reentry { leg, .. } = &event {
            self.phase = Phase::Holding(*leg);
            self.reentries += 1;
        }
        self.events.push(event);
    }

    pub(super) fn refused(&mut self, event: RuleEvent, phase: Phase) {
        self.events.push(event);
        self.phase = phase;
    }
}
