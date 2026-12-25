use crate::catalogue::judged::Judged;
use crate::catalogue::object::Reason;
use crate::exchange::Exchange;
use crate::stand_ins::{BareCharge, Listed, bare_lots, stood_in_charges};
use crate::tables::{
    ChargeBasis, ChargeRow, InstrumentKind, LotSizeRow, Segment, SessionRow, session_in_force,
};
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

pub(crate) fn lots(
    instrument: &'static str,
    name: &str,
    kind: InstrumentKind,
    listed: impl Iterator<Item = Listed>,
    lot_sizes: &[LotSizeRow],
) -> Judged {
    match bare_lots(lot_sizes, name, kind, listed) {
        Ok(bare_lots) => Judged {
            bare_lots,
            ..Judged::default()
        },
        Err(expiry) => Judged::refused([no_lot_size(instrument, name, kind, expiry)]),
    }
}

fn no_lot_size(instrument: &'static str, name: &str, kind: InstrumentKind, expiry: Date) -> Reason {
    let message = format!(
        "no {} lot size of {name} applies to the contract expiring on {expiry}",
        kind.name()
    );
    let reason = Reason::new("no_lot_size", Some(instrument), message);
    reason.with("kind", kind.name()).with("expiry", expiry)
}

pub(crate) fn charges(
    instrument: &'static str,
    charges: &[ChargeRow],
    (exchange, kind): (Exchange, InstrumentKind),
    date: Date,
    days: impl Iterator<Item = Date> + Clone,
) -> Judged {
    let trades = |row: &ChargeRow| {
        let own = row.exchange == exchange && row.instrument_kind == kind;
        own && row.basis != ChargeBasis::SettlementValue
    };
    if !charges.iter().any(trades) {
        let message = format!("{} has no {} charge rates", exchange.name(), kind.name());
        let reason = Reason::new("no_charge_rate", Some(instrument), message)
            .with("exchange", exchange.name())
            .with("kind", kind.name());
        return Judged::refused([reason]);
    }
    let (stood, bare) = stood_in_charges(charges, (exchange, kind), date, days);
    let reasons = bare
        .into_iter()
        .map(|bare| no_charge_rate((instrument, exchange, kind), bare, date));
    Judged {
        charges: stood,
        ..Judged::refused(reasons)
    }
}

fn no_charge_rate(
    (instrument, exchange, kind): (&'static str, Exchange, InstrumentKind),
    bare: BareCharge,
    date: Date,
) -> Reason {
    let (component, side) = (bare.component.name(), bare.side.name());
    let message = format!(
        "no {component}{} rate for {side} on {} {} is in force on {date}",
        if bare.settles { " settlement" } else { "" },
        exchange.name(),
        kind.name()
    );
    let reason = Reason::new("no_charge_rate", Some(instrument), message)
        .with("exchange", exchange.name())
        .with("kind", kind.name())
        .with("component", component)
        .with("side", side)
        .with("date", date);
    match bare.settles {
        true => reason.with("basis", ChargeBasis::SettlementValue.name()),
        false => reason,
    }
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
