use super::books::book_risk;
use super::document::{CheckOn, Leg, Momentum, ReentryKind};
use super::in_force_lines::{ConditionsInForce, LevelMark, RangeInForce};
use super::levels::{Bound, ONE, action_of, scaled_level};
use super::overall::level_of;
use super::strategy::{EntrySeconds, Strategy};
use super::values::Percent;
use crate::sim::book::Sim;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LegInForce {
    pub stop: Option<i128>,
    pub target: Option<i128>,
    pub judged: Option<i128>,
    pub reentry: Option<i128>,
    pub noted: Option<i128>,
    pub momentum: Option<i128>,
    pub range_stop: Option<i128>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BookInForce {
    pub mtm: Option<i64>,
    pub base: Option<i128>,
    pub side: Option<i128>,
    pub stop: Option<i128>,
    pub target: Option<i128>,
    pub max_loss: Option<i128>,
    pub max_profit: Option<i128>,
    pub hybrid: Vec<(&'static str, i128)>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct InForce {
    pub legs: Vec<LegInForce>,
    pub book: BookInForce,
    pub conditions: ConditionsInForce,
    pub range: RangeInForce,
    pub marks: Vec<LevelMark>,
}

fn paise(price: i64) -> i128 {
    i128::from(price) * ONE
}

pub fn trigger(momentum: &Momentum, noted: i64) -> Option<i128> {
    let scaled = |ppb: i64, up: bool| {
        let by = i128::from(noted) * i128::from(ppb);
        if up {
            paise(noted) + by
        } else {
            paise(noted) - by
        }
    };
    match momentum {
        Momentum::PctUp { value } => value.literal().map(|Percent(ppb)| scaled(ppb, true)),
        Momentum::PctDown { value } => value.literal().map(|Percent(ppb)| scaled(ppb, false)),
        Momentum::PointsUp { value } => value.literal().map(|points| paise(noted + points)),
        Momentum::PointsDown { value } => value.literal().map(|points| paise(noted - points)),
    }
}

fn is_at_cost(kind: ReentryKind) -> bool {
    matches!(kind, ReentryKind::ReCost | ReentryKind::ReCostReverse)
}

impl Strategy<'_> {
    pub fn in_force(&self, sim: &Sim<'_>, second: u64, ltp_mtm: Option<i64>) -> Option<InForce> {
        if self.bars.stepped != second {
            return None;
        }
        let document = self.rules.document;
        let legs = document
            .every_leg()
            .enumerate()
            .map(|(index, leg)| self.leg_in_force(sim, index, leg, second))
            .collect();
        Some(InForce {
            legs,
            book: self.book_in_force(sim, second, ltp_mtm),
            conditions: self.conditions_in_force(sim, second),
            range: self.range_in_force(second),
            marks: self.marks_at(sim, second),
        })
    }

    fn entering(&self, second: u64) -> bool {
        match self.entry {
            EntrySeconds::At(at) => second <= at,
            EntrySeconds::Between(_, end) => second <= end,
        }
    }

    fn leg_in_force(&self, sim: &Sim<'_>, index: usize, given: &Leg, second: u64) -> LegInForce {
        let day = &self.legs[index];
        let leg = day.resolved.as_deref().unwrap_or(given);
        let id = index as u16;
        let held = sim.position(id);
        let mut found = LegInForce {
            reentry: day
                .armed
                .filter(|armed| is_at_cost(armed.kind()))
                .and(day.first_fill)
                .map(paise),
            ..LegInForce::default()
        };
        if let Some(position) = held {
            let action = action_of(position.side);
            let (entry, fill) = (position.entry.fill_price, position.entry.fill_id);
            found.stop = day.guard.stop_of(fill);
            found.target = leg
                .risk
                .target
                .as_ref()
                .and_then(|level| scaled_level(level, Bound::Target, action, entry));
            let judging = !matches!(leg.risk.check_on, CheckOn::Ltp);
            found.judged = day.guard.judged_of(fill).filter(|_| judging).map(paise);
            found.range_stop = day.range_stop.map(|stop| paise(stop.level()));
        }
        let first = !day.entered && self.entering(second);
        let waiting = held.is_none() && !sim.has_pending(id) && (first || day.armed.is_some());
        if let (Some(momentum), Some(noted), true) = (&leg.momentum, day.noted, waiting) {
            found.noted = Some(paise(noted));
            found.momentum = trigger(momentum, noted);
        }
        found
    }

    fn book_in_force(&self, sim: &Sim<'_>, second: u64, ltp_mtm: Option<i64>) -> BookInForce {
        let judged = self.overall.judged_at(second);
        let mtm = judged.map(|marked| marked.mtm).or(ltp_mtm);
        let empty = BookInForce {
            mtm,
            ..BookInForce::default()
        };
        let Some(risk) = &self.rules.document.overall_risk else {
            return empty;
        };
        let traded = self.legs.iter().any(|leg| leg.first_premium.is_some());
        let ended = self.closed_all || self.side_book.ended;
        if ended || !traded || !self.book_open(sim) {
            return empty;
        }
        let premium = self.first_premium();
        let Some(offset) = self.day_offset(sim, second) else {
            return empty;
        };
        let base = paise(self.overall.base().saturating_add(offset));
        let limits = risk.daily_limits.as_ref();
        let limit =
            |chosen: Option<i64>, sign: i128| chosen.map(|paise| sign * i128::from(paise) * ONE);
        BookInForce {
            mtm,
            base: Some(base),
            side: self
                .condition_day
                .side
                .filter(|_| self.per_side())
                .and_then(|side| i128::try_from(side).ok())
                .map(|side| side * ONE),
            stop: self
                .overall
                .stop_level(
                    book_risk(&self.side_risks, self.condition_day.side, risk),
                    premium,
                )
                .map(|stop| base + stop),
            target: risk
                .target
                .as_ref()
                .and_then(|level| level_of(level, 1, premium))
                .map(|target| base + target),
            max_loss: limit(
                limits.and_then(|limits| limits.max_loss_paise.as_ref()?.literal()),
                -1,
            ),
            max_profit: limit(
                limits.and_then(|limits| limits.max_profit_paise.as_ref()?.literal()),
                1,
            ),
            hybrid: risk
                .hybrid_stop_loss
                .as_ref()
                .zip(judged)
                .map(|(hybrid, marked)| self.overall.hybrid_levels(hybrid, marked))
                .unwrap_or_default(),
        }
    }
}
