use crate::costs::charges::{Charged, Tables, Trade, charge};
use crate::costs::units::NANO;
use crate::exchange::Exchange;
use crate::results::fills::{Fill, Side};
use crate::results::settings::SlippageScope;
use crate::tables::InstrumentKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Percentage {
    pub ppb: i64,
    pub scope: SlippageScope,
}

pub fn in_scope(scope: SlippageScope, fill: &Fill) -> bool {
    match scope {
        SlippageScope::EveryFill => true,
        SlippageScope::EntryOnly => fill.opens,
        SlippageScope::ExitOnly => !fill.opens,
    }
}

pub fn moved_price_nano(fill: &Fill, ppb: i64) -> i128 {
    let price = i128::from(fill.fill_price);
    match fill.side {
        Side::Sell => price * (NANO - i128::from(ppb)),
        Side::Buy => price * (NANO + i128::from(ppb)),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booked {
    pub pct_nano: Option<i128>,
    pub charged: Option<Charged>,
}

pub fn book(
    fill: &Fill,
    percentage: Option<Percentage>,
    tables: &Tables<'_>,
    exchange: Exchange,
    kind: InstrumentKind,
) -> Booked {
    let moved = percentage.filter(|percentage| in_scope(percentage.scope, fill));
    let price_nano = match moved {
        Some(percentage) => moved_price_nano(fill, percentage.ppb),
        None => i128::from(fill.fill_price) * NANO,
    };
    let pct_nano = percentage.map(|percentage| match moved {
        Some(_) => {
            i128::from(fill.fill_price) * i128::from(percentage.ppb) * i128::from(fill.quantity)
        }
        None => 0,
    });
    let charged = (!fill.unfilled_at_close).then(|| {
        charge(
            tables,
            &Trade {
                date: fill.date,
                exchange,
                kind,
                side: fill.side,
                price_nano,
                quantity: fill.quantity,
            },
        )
    });
    Booked { pct_nano, charged }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/slippage.rs"]
mod tests;
