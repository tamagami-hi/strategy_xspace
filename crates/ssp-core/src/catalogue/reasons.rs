use crate::catalogue::object::Reason;
use crate::exchange::Exchange;
use crate::tables::{
    ChargeBasis, ChargeComponent, ChargeRow, ChargeSide, InstrumentKind, LotSizeRow, Segment,
    SessionRow, charge_in_force, lot_size_in_force, session_in_force,
};
use std::collections::BTreeSet;
use time::Date;

fn text(date: Option<Date>) -> String {
    date.map(|date| date.to_string()).unwrap_or_default()
}

pub(crate) fn unclassified(name: &str, instrument: Option<&'static str>) -> Reason {
    let message = format!("{name} is in the archive, but no exchange is classified for it");
    Reason::new("unclassified", instrument, message)
}

pub(crate) fn span(reason: Reason, from: Option<Date>, to: Option<Date>) -> Reason {
    reason.with("from", text(from)).with("to", text(to))
}

pub(crate) fn no_days(
    instrument: &'static str,
    name: &str,
    from: Option<Date>,
    to: Option<Date>,
) -> Reason {
    let message = format!(
        "the archive holds no {instrument} day of {name} from {} to {}",
        text(from),
        text(to)
    );
    span(Reason::new("no_days", Some(instrument), message), from, to)
}

pub(crate) fn no_lot_size(
    instrument: &'static str,
    name: &str,
    kind: InstrumentKind,
    expiries: impl Iterator<Item = Date>,
    lot_sizes: &[LotSizeRow],
) -> Option<Reason> {
    let expiry = expiries
        .filter(|expiry| lot_size_in_force(lot_sizes, name, kind, *expiry).is_none())
        .min()?;
    let message = format!(
        "no {} lot size of {name} applies to the contract expiring on {expiry}",
        kind.name()
    );
    let reason = Reason::new("no_lot_size", Some(instrument), message);
    Some(reason.with("kind", kind.name()).with("expiry", expiry))
}

pub(crate) fn no_charge_rates(
    instrument: &'static str,
    charges: &[ChargeRow],
    exchange: Exchange,
    kind: InstrumentKind,
    date: Date,
) -> Vec<Reason> {
    let of_kind = |row: &&ChargeRow| row.exchange == exchange && row.instrument_kind == kind;
    let settles = |row: &ChargeRow| row.basis == ChargeBasis::SettlementValue;
    let (settling, trading): (Vec<ChargeRow>, Vec<ChargeRow>) =
        charges.iter().filter(of_kind).cloned().partition(settles);
    if trading.is_empty() {
        let message = format!("{} has no {} charge rates", exchange.name(), kind.name());
        let reason = Reason::new("no_charge_rate", Some(instrument), message)
            .with("exchange", exchange.name())
            .with("kind", kind.name());
        return vec![reason];
    }
    let held: BTreeSet<(ChargeComponent, ChargeSide, bool)> = trading
        .iter()
        .chain(&settling)
        .map(|row| (row.component, row.side, settles(row)))
        .collect();
    let missing = held.into_iter().filter(|(component, side, settled)| {
        let rows = if *settled { &settling } else { &trading };
        charge_in_force(rows, exchange, kind, *component, *side, date).is_none()
    });
    missing
        .map(|(component, side, settled)| {
            let message = format!(
                "no {}{} rate for {} on {} {} is in force on {date}",
                component.name(),
                if settled { " settlement" } else { "" },
                side.name(),
                exchange.name(),
                kind.name()
            );
            let reason = Reason::new("no_charge_rate", Some(instrument), message)
                .with("exchange", exchange.name())
                .with("kind", kind.name())
                .with("component", component.name())
                .with("side", side.name())
                .with("date", date);
            match settled {
                true => reason.with("basis", ChargeBasis::SettlementValue.name()),
                false => reason,
            }
        })
        .collect()
}

pub(crate) fn no_session(
    instrument: &'static str,
    sessions: &[SessionRow],
    exchange: Exchange,
    segment: Segment,
    date: Date,
) -> Option<Reason> {
    if session_in_force(sessions, exchange, segment, date).is_some() {
        return None;
    }
    let message = format!(
        "no {} {} session is in force on {date}",
        exchange.name(),
        segment.name()
    );
    let reason = Reason::new("no_session", Some(instrument), message)
        .with("exchange", exchange.name())
        .with("segment", segment.name())
        .with("date", date);
    Some(reason)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/catalogue/reasons.rs"]
mod tests;
