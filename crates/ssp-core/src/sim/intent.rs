use super::fill::{Model, on_tick};
use super::order::Pending;
use super::quote::Quote;
use super::record::Filled;
use crate::results::fills::Side;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    Market,
    Limit { price_paise: i64 },
    StopMarket { trigger_paise: i64, on: TriggerOn },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TriggerOn {
    Ltp,
    Touch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Triggered {
    pub second: u64,
    pub touch: Option<i64>,
}

pub fn marketable(side: Side, price: i64, limit: i64) -> bool {
    match side {
        Side::Buy => price <= limit,
        Side::Sell => price >= limit,
    }
}

pub fn crossed(on: TriggerOn, side: Side, quote: &Quote, trigger: i64) -> bool {
    let watched = match on {
        TriggerOn::Ltp => quote.ltp,
        TriggerOn::Touch => quote.touch(side).map(|(price, _)| price),
    };
    watched.is_some_and(|price| match side {
        Side::Buy => price >= trigger,
        Side::Sell => price <= trigger,
    })
}

fn priced_at(model: Model, quote: &Quote, pending: &Pending, now: u64) -> Option<Filled> {
    let (moved, displayed) = model.price(quote, pending.order.side)?;
    let moved = pending
        .tick_paise
        .map_or(moved, |tick| on_tick(moved, tick, pending.order.side));
    let tick = pending.sale_tick().map(|floor| floor.tick_paise);
    let floor = model.sale_floor(tick, quote.ltp);
    let floor = floor.filter(|floor| moved < *floor);
    Some(Filled {
        second: now,
        price: floor.unwrap_or(moved),
        displayed,
        at_decision_touch: false,
        unfilled_at_close: false,
        floored_from: floor.map(|_| moved),
    })
}

pub fn evaluate(
    model: Model,
    pending: &mut Pending,
    quote: Option<Quote>,
    now: u64,
) -> Option<Filled> {
    let quote = quote.filter(|quote| !(pending.opens && quote.lacks_oi()))?;
    let side = pending.order.side;
    if let Intent::StopMarket { trigger_paise, on } = pending.intent
        && pending.triggered.is_none()
    {
        if !crossed(on, side, &quote, trigger_paise) {
            return None;
        }
        pending.triggered = Some(Triggered {
            second: now,
            touch: model.price(&quote, side).map(|(price, _)| price),
        });
    }
    let priced = priced_at(model, &quote, pending, now);
    if now < pending.ready() + pending.latency(model) {
        if now > pending.ready() && !matches!(pending.intent, Intent::Limit { .. }) {
            pending.last_touch = priced.or(pending.last_touch);
        }
        return None;
    }
    pending.due.get_or_insert(now);
    match pending.intent {
        Intent::Limit { price_paise } => {
            priced.filter(|filled| marketable(side, filled.price, price_paise))
        }
        Intent::Market | Intent::StopMarket { .. } => priced,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/intent.rs"]
mod tests;
