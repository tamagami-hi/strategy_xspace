use crate::catalogue::object::{Catalogue, Reason, UnderlyingEntry};
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};

pub const SECONDS: &str = "seconds";
pub const MINUTES: &str = "minutes";
const INDEX: &str = "index";

pub(crate) fn mark_seconds(entry: &mut UnderlyingEntry) {
    if entry.instruments.iter().any(|found| found.days > 0) {
        entry.sources.push(SECONDS);
    }
}

pub(crate) fn sort_entries(entries: &mut [UnderlyingEntry]) {
    entries.sort_by(|a, b| {
        let order = |entry: &UnderlyingEntry| (entry.kind != INDEX, entry.name.as_bytes().to_vec());
        order(a).cmp(&order(b))
    });
}

pub fn with_minutes(catalogue: &mut Catalogue, minutes: &[String]) {
    for name in minutes {
        let listed = catalogue
            .underlyings
            .iter_mut()
            .find(|entry| entry.kind == INDEX && entry.name == *name);
        match listed {
            Some(entry) => entry.sources.push(MINUTES),
            None => catalogue.underlyings.push(minutes_only(name)),
        }
    }
    sort_entries(&mut catalogue.underlyings);
}

fn minutes_only(name: &str) -> UnderlyingEntry {
    let exchange = exchange_of(UnderlyingKind::Index, name);
    let message = format!(
        "the archive holds no day of {name}; FYERS's minute candles hold its option chain, which a replay and an ohlc run read"
    );
    UnderlyingEntry {
        name: name.to_string(),
        kind: INDEX,
        exchange: exchange.map(Exchange::name),
        derivatives_segment: exchange.map(Exchange::derivatives_segment),
        instruments: Vec::new(),
        untrusted_days: Vec::new(),
        unregistered_days: Vec::new(),
        backtestable: false,
        reasons: vec![Reason::new("minutes_only", None, message)],
        sources: vec![MINUTES],
    }
}
