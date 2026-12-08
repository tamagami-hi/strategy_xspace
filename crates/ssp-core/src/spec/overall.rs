use super::document::{CheckOn, HybridMode, HybridStopLoss, OverallLevel, OverallRisk, ReentryOn};
use super::levels::{ONE, action_of, watched};
use super::strategy::{Moment, Strategy};
use super::values::Percent;
use crate::results::fills::FillReason;
use crate::sim::book::Sim;
use crate::sim::quote::Quotes;
use crate::sim::record::Position;
use crate::view::{Holds, View};
use serde_json::{Value, json};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct OpenPremium {
    entered: i128,
    now: i128,
}

impl OpenPremium {
    pub(super) fn add(&mut self, position: &Position, price: i64) {
        let quantity = i128::from(position.quantity) * -i128::from(position.direction());
        self.entered += i128::from(position.entry.fill_price) * quantity;
        self.now += i128::from(price) * quantity;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Marked {
    pub(super) mtm: i64,
    pub(super) cycle: i64,
    pub(super) premium: OpenPremium,
}

impl Marked {
    pub(super) fn starting((mtm, cycle): (i64, i64)) -> Self {
        Self {
            mtm,
            cycle,
            premium: OpenPremium::default(),
        }
    }

    pub(super) fn add(mut self, position: &Position, price: i64, in_book: bool) -> Option<Self> {
        let pnl = position.pnl_at(price)?;
        self.mtm = self.mtm.checked_add(pnl)?;
        if in_book {
            self.cycle = self.cycle.checked_add(pnl)?;
            self.premium.add(position, price);
        }
        Some(self)
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct OverallGuard {
    base: i64,
    best: i64,
    hard: bool,
    lowest: Option<i128>,
    judged: Option<(u64, Marked)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OverallExit {
    pub(super) kind: &'static str,
    pub(super) reason: FillReason,
    pub(super) on: Option<ReentryOn>,
    pub(super) detail: Value,
    pub(super) level: Option<i128>,
}

pub(super) fn level_of(level: &OverallLevel, sign: i128, premium: Option<i128>) -> Option<i128> {
    match level {
        OverallLevel::Mtm { value_paise } => {
            value_paise.literal().map(|paise| i128::from(paise) * ONE)
        }
        OverallLevel::PremiumPct { value } => {
            let Percent(ppb) = value.literal()?;
            premium.map(|premium| sign * premium * i128::from(ppb))
        }
    }
}

fn cut_loss(hybrid: &HybridStopLoss, entered: i128, now: i128) -> Option<&'static str> {
    if now >= i128::from(hybrid.hard_sl.literal()?) {
        return Some("hard");
    }
    let Percent(ppb) = hybrid.activation_decay_percent.literal()?;
    let past = (now - entered)
        .checked_mul(ONE)?
        .checked_sub(entered.checked_mul(i128::from(ppb))?)?;
    if entered == 0 || past < 0 {
        return None;
    }
    let scaling = i128::from(hybrid.scaling_factor.as_ref()?.literal()?);
    let base = i128::from(hybrid.base_sl.literal()?);
    let lowered = past.checked_mul(100)?.checked_mul(scaling)?;
    let stop = base
        .checked_mul(entered)?
        .checked_mul(ONE)?
        .checked_sub(lowered)?;
    (now.checked_mul(entered)?.checked_mul(ONE)? >= stop).then_some("base")
}

fn scaled_cut(hybrid: &HybridStopLoss, entered: i128, now: i128) -> Option<i128> {
    let Percent(ppb) = hybrid.activation_decay_percent.literal()?;
    let risen = (now - entered).checked_mul(ONE)? >= entered.checked_mul(i128::from(ppb))?;
    if entered == 0 || !risen {
        return None;
    }
    let scaled = 100 * i128::from(hybrid.scaling_factor.as_ref()?.literal()?);
    let base = i128::from(hybrid.base_sl.literal()?);
    let reach = base.checked_mul(ONE)? + scaled.checked_mul(ONE + i128::from(ppb))?;
    entered.checked_mul(reach)?.checked_div(entered + scaled)
}

impl OverallGuard {
    pub(super) fn base(&self) -> i64 {
        self.base
    }

    pub(super) fn judged_at(&self, second: u64) -> Option<Marked> {
        self.judged
            .filter(|(at, _)| *at == second)
            .map(|(_, marked)| marked)
    }

    pub(super) fn stop_level(&self, risk: &OverallRisk, premium: Option<i128>) -> Option<i128> {
        self.stop(risk, premium).map(|(stop, _)| stop)
    }

    pub(super) fn hybrid_levels(
        &self,
        hybrid: &HybridStopLoss,
        marked: Marked,
    ) -> Vec<(&'static str, i128)> {
        let OpenPremium { entered, now } = marked.premium;
        let sign = if entered < 0 { -1 } else { 1 };
        let on_mtm = |level: i128| (i128::from(marked.mtm) + now) * ONE - sign * level;
        let flat = |level: Option<i64>| level.map(|level| i128::from(level) * ONE);
        let (entered, now) = (entered.abs(), now.abs());
        let mut found = match hybrid.mode {
            HybridMode::ProtectProfit if self.hard => {
                vec![("hard", flat(hybrid.hard_sl.literal()))]
            }
            HybridMode::ProtectProfit => vec![("base", flat(hybrid.base_sl.literal()))],
            HybridMode::CutLoss => vec![
                ("hard", flat(hybrid.hard_sl.literal())),
                ("base", scaled_cut(hybrid, entered, now)),
            ],
        };
        let distance = hybrid
            .trail_distance_paise
            .as_ref()
            .and_then(|d| d.literal());
        let lowest = self.lowest.filter(|_| hybrid.trail_down_with_profit);
        let trail = lowest
            .zip(distance)
            .map(|(low, by)| (low + i128::from(by)) * ONE);
        if hybrid.trail_down_with_profit && distance.is_some() {
            found.push(("trail", trail));
        }
        found
            .into_iter()
            .filter_map(|(name, level)| Some((name, on_mtm(level?))))
            .collect()
    }

    pub(super) fn restart(&mut self, base: i64) {
        *self = Self {
            base,
            ..Self::default()
        };
    }

    fn stop(&self, risk: &OverallRisk, premium: Option<i128>) -> Option<(i128, bool)> {
        let initial = risk
            .stop_loss
            .as_ref()
            .and_then(|level| level_of(level, -1, premium));
        let trailed = risk
            .trailing
            .as_ref()
            .zip(initial)
            .and_then(|(rule, stop)| {
                let x = rule.x_paise.literal().filter(|x| *x > 0)?;
                let y = rule.y_paise.literal()?;
                Some(stop + i128::from(self.best / x) * i128::from(y) * ONE)
            });
        let locked = risk.lock_and_trail.as_ref().and_then(|lock| {
            let at = lock.lock_at_paise.literal()?;
            let every = lock
                .trail_every_paise
                .literal()
                .filter(|every| *every > 0)?;
            let steps = i128::from(self.best.checked_sub(at).filter(|over| *over >= 0)? / every);
            let by = i128::from(lock.trail_by_paise.literal()?);
            Some((i128::from(lock.lock_profit_paise.literal()?) + steps * by) * ONE)
        });
        let highest = [initial, trailed, locked].into_iter().flatten().max()?;
        Some((highest, Some(highest) != initial))
    }

    fn protect_profit(&self, hybrid: &HybridStopLoss, now: i128) -> Option<&'static str> {
        let (stop, level) = if self.hard {
            ("hard", hybrid.hard_sl.literal()?)
        } else {
            ("base", hybrid.base_sl.literal()?)
        };
        (now >= i128::from(level)).then_some(stop)
    }

    fn trail(&self, hybrid: &HybridStopLoss, now: i128) -> Option<&'static str> {
        let distance = hybrid.trail_distance_paise.as_ref()?.literal()?;
        let lowest = self.lowest.filter(|_| hybrid.trail_down_with_profit)?;
        (now >= lowest.checked_add(i128::from(distance))?).then_some("trail")
    }

    fn hybrid(&self, hybrid: &HybridStopLoss, premium: OpenPremium) -> Option<OverallExit> {
        let (entered, now) = (premium.entered.abs(), premium.now.abs());
        let stop = match hybrid.mode {
            HybridMode::ProtectProfit => self.protect_profit(hybrid, now),
            HybridMode::CutLoss => cut_loss(hybrid, entered, now),
        };
        stop.or_else(|| self.trail(hybrid, now))
            .map(|stop| OverallExit {
                kind: "hybrid_stop",
                reason: FillReason::OverallSl,
                on: Some(ReentryOn::StopLoss),
                detail: json!({ "stop": stop, "premium_paise": i64::try_from(now).ok() }),
                level: None,
            })
    }

    fn follow(&mut self, hybrid: &HybridStopLoss, premium: OpenPremium) {
        let (entered, now) = (premium.entered.abs(), premium.now.abs());
        self.lowest = Some(self.lowest.map_or(now, |lowest| lowest.min(now)));
        let Some(Percent(ppb)) = hybrid.activation_decay_percent.literal() else {
            return;
        };
        if entered > 0 && (entered - now) * ONE >= entered * i128::from(ppb) {
            self.hard = true;
        }
    }

    pub(super) fn limit(risk: &OverallRisk, mtm: i64) -> Option<OverallExit> {
        let limits = risk.daily_limits.as_ref()?;
        let reached = |limit: &'static str, reason| OverallExit {
            kind: "daily_limit",
            reason,
            on: None,
            detail: json!({ "limit": limit, "mtm_paise": mtm }),
            level: None,
        };
        let loss = limits.max_loss_paise.as_ref().and_then(|max| max.literal());
        let profit = limits.max_profit_paise.as_ref();
        let profit = profit.and_then(|max| max.literal());
        if loss.is_some_and(|max| i128::from(mtm) <= -i128::from(max)) {
            Some(reached("max_loss", FillReason::OverallSl))
        } else if profit.is_some_and(|max| mtm >= max) {
            Some(reached("max_profit", FillReason::Target))
        } else {
            None
        }
    }

    fn judge(
        &mut self,
        risk: &OverallRisk,
        marked: Marked,
        premium: Option<i128>,
    ) -> Option<OverallExit> {
        self.judge_book(risk, marked, premium)
            .or_else(|| Self::limit(risk, marked.mtm))
    }

    pub(super) fn judge_side(
        &mut self,
        second: u64,
        risk: &OverallRisk,
        marked: Marked,
        premium: Option<i128>,
    ) -> Option<OverallExit> {
        self.judged = Some((second, marked));
        self.judge_book(risk, marked, premium)
    }

    fn judge_book(
        &mut self,
        risk: &OverallRisk,
        marked: Marked,
        premium: Option<i128>,
    ) -> Option<OverallExit> {
        let mtm = marked.cycle.saturating_sub(self.base);
        let detail = json!({ "mtm_paise": mtm });
        let scaled = i128::from(mtm) * ONE;
        let hybrid = risk.hybrid_stop_loss.as_ref();
        if let Some(exit) = hybrid.and_then(|hybrid| self.hybrid(hybrid, marked.premium)) {
            return Some(exit);
        }
        if let Some((stop, moved)) = self.stop(risk, premium)
            && scaled <= stop
        {
            let kind = if moved {
                "overall_trail"
            } else {
                "overall_stop"
            };
            return Some(OverallExit {
                kind,
                reason: FillReason::OverallSl,
                on: Some(ReentryOn::StopLoss),
                detail,
                level: Some(stop),
            });
        }
        let target = risk.target.as_ref();
        let target = target.and_then(|level| level_of(level, 1, premium));
        if target.is_some_and(|target| scaled >= target) {
            return Some(OverallExit {
                kind: "overall_target",
                reason: FillReason::Target,
                on: Some(ReentryOn::Target),
                detail,
                level: target,
            });
        }
        self.best = self.best.max(mtm);
        if let Some(hybrid) = hybrid {
            self.follow(hybrid, marked.premium);
        }
        None
    }
}

impl Strategy<'_> {
    pub(super) fn overall_risk<D: Holds>(
        &mut self,
        view: &mut View<'_, D>,
        sim: &mut Sim<'_>,
        now: Moment,
    ) {
        let Some(risk) = &self.rules.document.overall_risk else {
            return;
        };
        if self.per_side() {
            self.side_risk(view, sim, now, risk);
            return;
        }
        let traded = self.legs.iter().any(|leg| leg.first_premium.is_some());
        if self.closed_all || !traded {
            return;
        }
        let Some(marked) = self.marked(view, sim, now, risk.check_on) else {
            return;
        };
        let premium = self.first_premium();
        self.overall.judged = Some((now.second, marked));
        let Some(exit) = self.overall.judge(risk, marked, premium) else {
            return;
        };
        self.square_off_crossed(view, sim, now, risk.check_on, (&exit, false));
        self.close_all();
        self.event(now.second, exit.kind, None, exit.detail);
        if let Some(on) = exit.on {
            self.arm_overall(on, now.second);
        }
    }

    pub(super) fn first_premium(&self) -> Option<i128> {
        self.legs
            .iter()
            .filter_map(|leg| leg.first_premium)
            .reduce(|sum, premium| sum + premium)
            .map(i128::abs)
            .filter(|premium| *premium > 0)
    }

    pub(super) fn marked<D: Holds>(
        &mut self,
        view: &mut View<'_, D>,
        sim: &Sim<'_>,
        now: Moment,
        check_on: CheckOn,
    ) -> Option<Marked> {
        if let CheckOn::CandleClose { timeframe } = check_on {
            return self.closed_mtm(view, sim, now, timeframe);
        }
        let mut marked = Marked::starting(self.cycle_start(now.realised)?);
        for index in 0..self.legs.len() {
            let Some(position) = sim.position(index as u16) else {
                continue;
            };
            let quote = Quotes::at(view, &position.instrument, now.second)?;
            let price = watched(&quote, check_on, action_of(position.side))?;
            marked = marked.add(position, price, self.in_book(position))?;
        }
        Some(marked)
    }
}
