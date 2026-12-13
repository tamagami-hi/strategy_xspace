use super::order::{Context, Pending, spread_slippage};
use super::quote::Instrument;
use crate::costs::charges::{Charged, Trade as Charge, charge};
use crate::costs::units::NANO;
use crate::results::fills::{ChargeComponents, DecisionPrices, Fill, FillReason, Side};
use crate::results::settings::DayOfWeek;
use crate::results::trades::Trade;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub leg: u16,
    pub instrument: Instrument,
    pub side: Side,
    pub lots: i32,
    pub lot: crate::costs::lots::Lot,
    pub quantity: i64,
    pub entry: Fill,
    pub re_entry_count: i16,
    pub vix_entry: Option<i64>,
    pub last_ltp: Option<(u64, i64)>,
    pub mae: i64,
    pub mfe: i64,
}

impl Position {
    pub fn direction(&self) -> i64 {
        match self.side {
            Side::Buy => 1,
            Side::Sell => -1,
        }
    }

    pub fn pnl_at(&self, price: i64) -> Option<i64> {
        let moved = i128::from(price - self.entry.fill_price);
        let pnl = moved * i128::from(self.quantity) * i128::from(self.direction());
        i64::try_from(pnl).ok()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Filled {
    pub second: u64,
    pub price: i64,
    pub displayed: Option<u64>,
    pub at_decision_touch: bool,
    pub unfilled_at_close: bool,
    pub floored_from: Option<i64>,
}

pub fn fill_row(
    context: &Context<'_>,
    pending: &Pending,
    filled: Filled,
    fill_id: u32,
) -> (Fill, Option<Charged>) {
    let order = &pending.order;
    let quantity = order.quantity();
    let charged = (!filled.unfilled_at_close).then(|| {
        charge(
            &context.tables,
            &Charge {
                date: context.date,
                exchange: order.instrument.charged_on(context.exchange),
                kind: order.instrument.kind(),
                side: order.side,
                price_nano: i128::from(filled.price) * NANO,
                quantity,
            },
        )
    });
    let components = charged
        .as_ref()
        .map_or(ChargeComponents::default(), |charged| charged.components);
    let delay = filled.second.saturating_sub(context.model.due(pending));
    let fill = Fill {
        fill_id,
        ts: (filled.second * 1000) as i64,
        date: context.date,
        decision_ts: (pending.decided * 1000) as i64,
        security_id: order.instrument.security_id,
        leg: order.leg,
        side: order.side,
        opens: pending.opens,
        quantity,
        lots: order.lots,
        lot_size: order.lot.size,
        lot_size_verified: order.lot.verified,
        fill_price: filled.price,
        decision: pending.decision,
        spread_slippage: spread_slippage(order.side, filled.price, pending.decision.ltp, quantity),
        charges: components,
        fill_delay_seconds: if filled.at_decision_touch {
            0
        } else {
            delay as i32
        },
        filled_at_decision_touch: filled.at_decision_touch,
        unfilled_at_close: filled.unfilled_at_close,
        displayed_qty: filled.displayed.map(|qty| qty as i64),
        exceeded_displayed_qty: filled.displayed.is_some_and(|qty| quantity as u64 > qty),
        settlement_approximate: false,
        reason: order.reason,
    };
    (fill, charged)
}

pub fn trade_row(
    underlying: &str,
    position: &Position,
    exit: Option<&Fill>,
    reason: crate::results::fills::FillReason,
    trade_id: u32,
) -> Trade {
    let entry = &position.entry;
    let gross = exit.and_then(|exit| position.pnl_at(exit.fill_price));
    let spread = exit.and_then(|exit| Some(entry.spread_slippage? + exit.spread_slippage?));
    let charges = exit.and_then(|exit| entry.charges.total()?.checked_add(exit.charges.total()?));
    let net = gross
        .zip(charges)
        .and_then(|(gross, charges)| (i128::from(gross) * NANO).checked_sub(charges));
    let expiry = position.instrument.expiry();
    let option = position.instrument.option_details();
    Trade {
        trade_id,
        leg: position.leg,
        security_id: position.instrument.security_id,
        underlying: position
            .instrument
            .source()
            .map_or(underlying, |(_, symbol)| symbol)
            .to_string(),
        option_type: option.map(|(side, _, _)| side),
        strike: option.map(|(_, strike, _)| strike),
        expiry,
        dte: expiry.and_then(|expiry| i16::try_from((expiry - entry.date).whole_days()).ok()),
        entry_ts: entry.ts,
        exit_ts: exit.map(|exit| exit.ts),
        entry_date: entry.date,
        weekday: DayOfWeek::of(entry.date),
        side: position.side,
        quantity: position.quantity,
        entry_price: entry.fill_price,
        exit_price: exit.map(|exit| exit.fill_price),
        gross_pnl: gross,
        spread_slippage: spread,
        charges,
        net_pnl: net,
        mae: position.mae,
        mfe: position.mfe,
        holding_seconds: exit.and_then(|exit| i32::try_from((exit.ts - entry.ts) / 1000).ok()),
        exit_reason: reason,
        re_entry_count: position.re_entry_count,
        entry_fill_id: entry.fill_id,
        exit_fill_id: exit.map(|exit| exit.fill_id),
        vix_entry: position.vix_entry,
    }
}

pub(super) fn settlement_fill(
    context: &Context<'_>,
    position: &Position,
    cash_paise: i64,
    charges: ChargeComponents,
    fill_id: u32,
) -> Fill {
    let second = context.close_second;
    Fill {
        fill_id,
        ts: (second * 1000) as i64,
        date: context.date,
        decision_ts: (second * 1000) as i64,
        security_id: position.instrument.security_id,
        leg: position.leg,
        side: position.side.opposite(),
        opens: false,
        quantity: position.quantity,
        lots: position.lots,
        lot_size: position.lot.size,
        lot_size_verified: position.lot.verified,
        fill_price: cash_paise,
        decision: DecisionPrices {
            ltp: None,
            bid: None,
            ask: None,
        },
        spread_slippage: Some(0),
        charges,
        fill_delay_seconds: 0,
        filled_at_decision_touch: false,
        unfilled_at_close: false,
        displayed_qty: None,
        exceeded_displayed_qty: false,
        settlement_approximate: true,
        reason: FillReason::Expiry,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/record.rs"]
mod tests;
