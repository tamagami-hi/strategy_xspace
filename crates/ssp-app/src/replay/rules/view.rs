use super::Rules;
use super::chain::{entered_of, targets};
use super::events::{Hits, Mark, RuleEvent};
use super::market::RuleMarket;
use crate::replay::book::{Leg, side_name};
use crate::replay::grid::MILLIS;
use serde_json::{Value, json};
use ssp_core::spec::document::{LegLevel, LegRisk, ReentryKind};
use ssp_core::spec::levels::{Bound, ONE, scaled_level, underlying_level};
use ssp_core::spec::risk::EXIT_AWAITS_PRICE;

fn paise(level: Option<i128>) -> Value {
    level.map_or(Value::Null, |level| json!(level as f64 / ONE as f64))
}

fn delta_of(level: Option<&LegLevel>) -> Value {
    match level {
        Some(LegLevel::Delta { value }) => value
            .literal()
            .map_or(Value::Null, |ratio| json!(ratio.value())),
        _ => Value::Null,
    }
}

fn kind_name(kind: ReentryKind) -> &'static str {
    match kind {
        ReentryKind::ReAsap => "re_asap",
        ReentryKind::ReAsapReverse => "re_asap_reverse",
        ReentryKind::ReCost => "re_cost",
        ReentryKind::ReCostReverse => "re_cost_reverse",
        ReentryKind::ReMomentum => "re_momentum",
        ReentryKind::ReMomentumReverse => "re_momentum_reverse",
    }
}

fn event_view(event: &RuleEvent) -> Value {
    match event {
        RuleEvent::Exit {
            second,
            leg,
            reason,
            price_paise,
        } => json!({
            "ts": second * MILLIS,
            "kind": "exit",
            "leg": leg,
            "reason": reason.name(),
            "price_paise": price_paise,
        }),
        RuleEvent::Awaits {
            second,
            leg,
            reason,
            spot_paise,
        } => json!({
            "ts": second * MILLIS,
            "kind": EXIT_AWAITS_PRICE,
            "leg": leg,
            "reason": reason.name(),
            "spot_paise": spot_paise,
        }),
        RuleEvent::Reentry {
            second,
            leg,
            price_paise,
            side,
        } => json!({
            "ts": second * MILLIS,
            "kind": "reentry",
            "leg": leg,
            "reason": "reentry",
            "side": side_name(*side),
            "price_paise": price_paise,
        }),
        RuleEvent::Refused {
            second,
            code,
            words,
        } => json!({
            "ts": second * MILLIS,
            "kind": "refused",
            "code": code,
            "words": words,
        }),
    }
}

fn hit_view(hits: Hits, second: u64) -> (Value, Value) {
    let seen = |hit: Option<u64>| {
        hit.filter(|at| *at <= second)
            .map_or(Value::Null, |at| json!(at * MILLIS))
    };
    (seen(hits.stop), seen(hits.target))
}

fn first_mark(root: &Leg, risk: &LegRisk, market: &dyn RuleMarket, second: u64) -> Mark {
    let entered = entered_of(root, risk, market, 0);
    let stop_loss = risk.stop_loss.as_ref();
    let stop = stop_loss
        .and_then(|level| scaled_level(level, Bound::Stop, entered.action, entered.premium));
    let spot_stop = stop_loss
        .zip(entered.spot)
        .and_then(|(level, spot)| underlying_level(level, Bound::Stop, entered.bullish, spot));
    let (target, spot_target) = targets(risk, &entered);
    Mark {
        second,
        leg: Some(root.id),
        stop,
        spot_stop,
        target,
        spot_target,
        waiting: None,
    }
}

impl Rules {
    pub fn risk_view(&self, leg: u16, second: u64) -> Value {
        self.in_force(leg, second)
            .map_or(Value::Null, |set| set.text.clone())
    }

    pub fn state_view(&self, root: &Leg, second: u64, market: &dyn RuleMarket) -> Value {
        let Some(set) = self.in_force(root.id, second) else {
            return Value::Null;
        };
        let root_id = root.id;
        let chain = self.chains.get(&root_id);
        let mark = chain.and_then(|chain| {
            let mut seen = chain.marks.iter().filter(|mark| mark.second <= second);
            seen.next_back().copied()
        });
        let events: Vec<&RuleEvent> = chain
            .map(|chain| {
                chain
                    .events
                    .iter()
                    .filter(|event| event.second() <= second)
                    .collect()
            })
            .unwrap_or_default();
        let reentries = events
            .iter()
            .filter(|event| matches!(event, RuleEvent::Reentry { .. }))
            .count() as u32;
        let rules = &set.rules;
        let most = rules
            .reentry
            .as_ref()
            .and_then(|reentry| reentry.max_count.literal());
        let Mark {
            leg,
            stop,
            spot_stop,
            target,
            spot_target,
            waiting,
            ..
        } = mark.unwrap_or_else(|| first_mark(root, &set.rules.risk, market, second));
        json!({
            "leg": leg,
            "stop_paise": paise(stop),
            "stop_underlying_paise": paise(spot_stop),
            "stop_delta": delta_of(rules.risk.stop_loss.as_ref()),
            "target_paise": paise(target),
            "target_underlying_paise": paise(spot_target),
            "target_delta": delta_of(rules.risk.target.as_ref()),
            "waiting": waiting.map(kind_name),
            "reentries": reentries,
            "reentries_left": most.map(|most| most.saturating_sub(reentries)),
            "events": events.into_iter().map(event_view).collect::<Vec<Value>>(),
        })
    }

    pub fn readings_view(&self, leg: &Leg, second: u64) -> Value {
        let root = leg.made_by.map_or(leg.id, |made| made.root);
        let readings = self
            .chains
            .get(&root)
            .and_then(|chain| chain.readings.get(&leg.id))
            .filter(|readings| readings.candles);
        let Some(readings) = readings else {
            return Value::Null;
        };
        let (acted_stop, acted_target) = hit_view(readings.acted, second);
        let (close_stop, close_target) = hit_view(readings.close, second);
        json!({
            "stop": { "acted_ts": acted_stop, "close_ts": close_stop },
            "target": { "acted_ts": acted_target, "close_ts": close_target },
        })
    }
}
