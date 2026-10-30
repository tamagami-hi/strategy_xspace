use crate::archive::layout::{INDICES, Underlying};
use crate::calendar::days::IndexDay;
use crate::catalogue::object::{Catalogue, InstrumentEntry, RangeAsked, Reason, UnderlyingEntry};
use crate::exchange::{Exchange, INDIA_VIX, UnderlyingKind, exchange_of};
use crate::registry::table::Registry;
use crate::tables::{
    ChargeComponent, ChargeRow, ChargeSide, InstrumentKind, LotSizeRow, Segment, SessionRow,
    charge_in_force, lot_size_in_force, session_in_force,
};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

const INDEX: &str = "index";
const SPOT: &str = "spot";
const OPTIONS: &str = "options";
const NIFTY: &str = "NIFTY";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Query {
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub include_untrusted_days: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    pub days: &'a [IndexDay],
    pub registry: &'a Registry,
    pub lot_sizes: &'a [LotSizeRow],
    pub charges: &'a [ChargeRow],
    pub sessions: &'a [SessionRow],
}

pub fn build_catalogue(inputs: &Inputs<'_>, query: &Query, as_of_ts: u64) -> Catalogue {
    let mut by_underlying: BTreeMap<Underlying, Vec<&IndexDay>> = BTreeMap::new();
    for day in inputs.days {
        let date = day.files.date;
        if query.from.is_none_or(|from| date >= from) && query.to.is_none_or(|to| date <= to) {
            by_underlying
                .entry(day.files.underlying)
                .or_default()
                .push(day);
        }
        by_underlying.entry(day.files.underlying).or_default();
    }
    let mut underlyings: Vec<UnderlyingEntry> = by_underlying
        .iter_mut()
        .map(|(underlying, days)| {
            days.sort_by_key(|day| day.files.date);
            index_entry(inputs, query, *underlying, days)
        })
        .collect();
    let nifty = Underlying::from_name(NIFTY).expect("NIFTY is an underlying's name");
    if let Some(days) = by_underlying.get(&nifty) {
        underlyings.push(india_vix(nifty, days));
    }
    underlyings.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    Catalogue {
        as_of_ts,
        range: (query.from.is_some() || query.to.is_some()).then(|| RangeAsked {
            from: query.from.map(|date| date.to_string()),
            to: query.to.map(|date| date.to_string()),
        }),
        include_untrusted_days: query.include_untrusted_days,
        underlyings,
    }
}

fn index_entry(
    inputs: &Inputs<'_>,
    query: &Query,
    underlying: Underlying,
    days: &[&IndexDay],
) -> UnderlyingEntry {
    let name = underlying.name();
    let source = format!("{INDICES}/{name}");
    let exchange = exchange_of(UnderlyingKind::Index, name);
    let trusted = days.iter().filter(|day| !day.axis_untrusted()).count() as u64;
    let reasons = option_reasons(inputs, query, underlying, exchange, days, trusted);
    let mut spot = instrument(SPOT, &source, days);
    spot.canonical = Some(true);
    let mut options = instrument(OPTIONS, &source, days);
    options.trusted_days = Some(trusted);
    options.backtestable = Some(reasons.is_empty());
    options.reasons = Some(reasons);
    let level = match exchange {
        None => vec![unclassified(name, None)],
        Some(_) => Vec::new(),
    };
    UnderlyingEntry {
        name: name.to_string(),
        kind: INDEX,
        exchange: exchange.map(Exchange::name),
        derivatives_segment: exchange.map(Exchange::derivatives_segment),
        untrusted_days: dates(days, |day| day.axis_untrusted()),
        unregistered_days: dates(days, |day| {
            !inputs.registry.is_registered(day.files.date, &source)
        }),
        backtestable: options.backtestable == Some(true),
        instruments: vec![spot, options],
        reasons: level,
    }
}

fn india_vix(nifty: Underlying, days: &[&IndexDay]) -> UnderlyingEntry {
    let exchange = exchange_of(UnderlyingKind::Index, INDIA_VIX);
    let mut spot = instrument(SPOT, &format!("{INDICES}/{}", nifty.name()), days);
    spot.canonical = Some(true);
    let message = format!("{INDIA_VIX} has no option, future or equity in the archive");
    UnderlyingEntry {
        name: INDIA_VIX.to_string(),
        kind: INDEX,
        exchange: exchange.map(Exchange::name),
        derivatives_segment: exchange.map(Exchange::derivatives_segment),
        instruments: vec![spot],
        untrusted_days: Vec::new(),
        unregistered_days: Vec::new(),
        backtestable: false,
        reasons: vec![Reason::new("no_tradable_instrument", None, message)],
    }
}

fn option_reasons(
    inputs: &Inputs<'_>,
    query: &Query,
    underlying: Underlying,
    exchange: Option<Exchange>,
    days: &[&IndexDay],
    trusted: u64,
) -> Vec<Reason> {
    let name = underlying.name();
    let mut reasons = Vec::new();
    if exchange.is_none() {
        reasons.push(unclassified(name, Some(OPTIONS)));
    }
    let first = days.first().map(|day| day.files.date);
    let last = days.last().map(|day| day.files.date);
    let (from, to) = (query.from.or(first), query.to.or(last));
    let text = |date: Option<Date>| date.map(|date| date.to_string()).unwrap_or_default();
    if days.is_empty() {
        let message = format!(
            "the archive holds no {OPTIONS} day of {name} from {} to {}",
            text(from),
            text(to)
        );
        reasons.push(span(
            Reason::new("no_days", Some(OPTIONS), message),
            from,
            to,
        ));
    } else if trusted == 0 && !query.include_untrusted_days {
        let message = format!(
            "every {OPTIONS} day of {name} from {} to {} has an untrusted strike axis (row 28)",
            text(from),
            text(to)
        );
        reasons.push(span(
            Reason::new("no_trusted_days", Some(OPTIONS), message),
            from,
            to,
        ));
    }
    let Some(exchange) = exchange else {
        return reasons;
    };
    let kind = InstrumentKind::IndexOption;
    let traded = days
        .iter()
        .filter(|day| query.include_untrusted_days || !day.axis_untrusted())
        .filter_map(|day| day.expiry_date());
    let unlotted = traded
        .filter(|expiry| lot_size_in_force(inputs.lot_sizes, name, kind, *expiry).is_none())
        .min();
    if let Some(expiry) = unlotted {
        let message = format!(
            "no {} lot size of {name} applies to the contract expiring on {expiry}",
            kind.name()
        );
        let reason = Reason::new("no_lot_size", Some(OPTIONS), message);
        reasons.push(reason.with("kind", kind.name()).with("expiry", expiry));
    }
    let Some(date) = from else {
        return reasons;
    };
    let held: BTreeSet<(ChargeComponent, ChargeSide)> = inputs
        .charges
        .iter()
        .filter(|row| row.exchange == exchange && row.instrument_kind == kind)
        .map(|row| (row.component, row.side))
        .collect();
    for (component, side) in held {
        if charge_in_force(inputs.charges, exchange, kind, component, side, date).is_none() {
            let message = format!(
                "no {} rate for {} on {} {} is in force on {date}",
                component.name(),
                side.name(),
                exchange.name(),
                kind.name()
            );
            let reason = Reason::new("no_charge_rate", Some(OPTIONS), message)
                .with("exchange", exchange.name())
                .with("kind", kind.name())
                .with("component", component.name())
                .with("side", side.name())
                .with("date", date);
            reasons.push(reason);
        }
    }
    let segment = Segment::Fo;
    if session_in_force(inputs.sessions, exchange, segment, date).is_none() {
        let message = format!(
            "no {} {} session is in force on {date}",
            exchange.name(),
            segment.name()
        );
        let reason = Reason::new("no_session", Some(OPTIONS), message)
            .with("exchange", exchange.name())
            .with("segment", segment.name())
            .with("date", date);
        reasons.push(reason);
    }
    reasons
}

fn instrument(instrument: &'static str, source: &str, days: &[&IndexDay]) -> InstrumentEntry {
    InstrumentEntry {
        instrument,
        source: source.to_string(),
        canonical: None,
        first_date: days.first().map(|day| day.files.date.to_string()),
        last_date: days.last().map(|day| day.files.date.to_string()),
        days: days.len() as u64,
        trusted_days: None,
        backtestable: None,
        reasons: None,
    }
}

fn unclassified(name: &str, instrument: Option<&'static str>) -> Reason {
    let message = format!("{name} is in the archive, but no exchange is classified for it");
    Reason::new("unclassified", instrument, message)
}

fn span(reason: Reason, from: Option<Date>, to: Option<Date>) -> Reason {
    let text = |date: Option<Date>| date.map(|date| date.to_string()).unwrap_or_default();
    reason.with("from", text(from)).with("to", text(to))
}

fn dates(days: &[&IndexDay], keep: impl Fn(&IndexDay) -> bool) -> Vec<String> {
    days.iter()
        .filter(|day| keep(day))
        .map(|day| day.files.date.to_string())
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/catalogue/build.rs"]
mod tests;
