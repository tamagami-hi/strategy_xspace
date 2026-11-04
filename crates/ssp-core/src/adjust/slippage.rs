use crate::costs::charges::{Charged, Tables, Trade, charge};
use crate::costs::units::{E18, NANO, ceil_div};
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
    if fill.is_settlement() {
        return false;
    }
    match scope {
        SlippageScope::EveryFill => true,
        SlippageScope::EntryOnly => fill.opens,
        SlippageScope::ExitOnly => !fill.opens,
    }
}

pub fn pct_cost_nano(fill: &Fill, percentage: Percentage) -> i128 {
    if !in_scope(percentage.scope, fill) {
        return 0;
    }
    i128::from(fill.fill_price) * i128::from(percentage.ppb) * i128::from(fill.quantity)
}

pub fn pct_cost_paise(fills: &[Fill], percentage: Percentage) -> Option<i64> {
    let nano = fills.iter().map(|fill| pct_cost_nano(fill, percentage));
    i64::try_from(ceil_div(nano.sum(), NANO)).ok()
}

pub fn moved_price_nano(fill: &Fill, ppb: i64) -> i128 {
    let price = i128::from(fill.fill_price);
    if fill.is_settlement() {
        return price * NANO;
    }
    match fill.side {
        Side::Sell => price * (NANO - i128::from(ppb)),
        Side::Buy => price * (NANO + i128::from(ppb)),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Booked {
    pub kind: InstrumentKind,
    pub pct_nano: Option<i128>,
    pub charged: Option<Charged>,
}

pub fn trade_kind(
    trade: &crate::results::trades::Trade,
    exit: Option<&Fill>,
    run: InstrumentKind,
) -> InstrumentKind {
    let equity = matches!(
        run,
        InstrumentKind::EquityIntraday | InstrumentKind::EquityDelivery
    );
    let closed_on_entry_day =
        exit.is_some_and(|exit| exit.date == trade.entry_date && !exit.unfilled_at_close);
    match (trade.option_type, trade.expiry) {
        (Some(_), _) => InstrumentKind::IndexOption,
        (None, Some(_)) if equity => InstrumentKind::StockFuture,
        (None, None) if equity && closed_on_entry_day => InstrumentKind::EquityIntraday,
        _ => run,
    }
}

pub fn book(
    fill: &Fill,
    percentage: Option<Percentage>,
    tables: &Tables<'_>,
    exchange: Exchange,
    kind: InstrumentKind,
) -> Booked {
    if fill.is_settlement() {
        return Booked {
            kind,
            pct_nano: percentage.map(|_| 0),
            charged: (!fill.unfilled_at_close).then(|| stored_settlement(fill)),
        };
    }
    let moved = percentage.filter(|percentage| in_scope(percentage.scope, fill));
    let price_nano = match moved {
        Some(percentage) => moved_price_nano(fill, percentage.ppb),
        None => i128::from(fill.fill_price) * NANO,
    };
    let pct_nano = percentage.map(|percentage| pct_cost_nano(fill, percentage));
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
    Booked {
        kind,
        pct_nano,
        charged,
    }
}

fn stored_settlement(fill: &Fill) -> Charged {
    let names = [
        "stt",
        "stt_on_exercise",
        "exchange_txn",
        "sebi_fee",
        "stamp_duty",
        "ipft",
        "clearing",
        "brokerage",
        "gst",
    ];
    let unknown = names
        .into_iter()
        .zip(fill.charges.each())
        .filter(|(_, part)| part.is_none())
        .map(|(name, _)| name)
        .collect();
    Charged {
        components: fill.charges,
        exact_e27: fill.charges.total().and_then(|nano| nano.checked_mul(E18)),
        unknown,
        unverified: false,
        rows: Vec::new(),
        brokerage_row: None,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/slippage.rs"]
mod tests;
