use super::fill::Model;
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

fn priced_at(model: Model, quote: &Quote, side: Side, now: u64) -> Option<Filled> {
    let (price, displayed) = model.price(quote, side)?;
    Some(Filled {
        second: now,
        price,
        displayed,
        at_decision_touch: false,
        unfilled_at_close: false,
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
    let due = |pending: &Pending| now >= pending.ready() + model.latency();
    match pending.intent {
        Intent::Market => due(pending)
            .then(|| priced_at(model, &quote, side, now))
            .flatten(),
        Intent::Limit { price_paise } => due(pending)
            .then(|| priced_at(model, &quote, side, now))
            .flatten()
            .filter(|filled| marketable(side, filled.price, price_paise)),
        Intent::StopMarket { trigger_paise, on } => {
            if pending.triggered.is_none() {
                if !crossed(on, side, &quote, trigger_paise) {
                    return None;
                }
                pending.triggered = Some(Triggered {
                    second: now,
                    touch: model.price(&quote, side).map(|(price, _)| price),
                });
            }
            due(pending)
                .then(|| priced_at(model, &quote, side, now))
                .flatten()
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/intent.rs"]
mod tests;
