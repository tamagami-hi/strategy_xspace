use crate::catalogue::object::{Catalogue, Reason, UnderlyingEntry};
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};

pub const SECONDS: &str = "seconds";
pub const MINUTES: &str = "minutes";
const INDEX: &str = "index";
const STOCK: &str = "stock";
const OPTIONS: &str = "options";
const EQUITY: &str = "equity";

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
    mark_minutes(catalogue, UnderlyingKind::Index, minutes);
}

pub fn with_stock_minutes(catalogue: &mut Catalogue, stocks: &[String]) {
    mark_minutes(catalogue, UnderlyingKind::Stock, stocks);
}

fn kind_name(kind: UnderlyingKind) -> &'static str {
    match kind {
        UnderlyingKind::Index => INDEX,
        UnderlyingKind::Stock => STOCK,
    }
}

fn run_reads(kind: UnderlyingKind) -> Vec<&'static str> {
    match kind {
        UnderlyingKind::Index => vec![OPTIONS],
        UnderlyingKind::Stock => vec![EQUITY],
    }
}

fn mark_minutes(catalogue: &mut Catalogue, kind: UnderlyingKind, names: &[String]) {
    for name in names {
        let listed = catalogue
            .underlyings
            .iter_mut()
            .find(|entry| entry.kind == kind_name(kind) && entry.name == *name);
        match listed {
            Some(entry) => {
                entry.sources.push(MINUTES);
                entry.minute_instruments = run_reads(kind);
            }
            None => catalogue.underlyings.push(minutes_only(kind, name)),
        }
    }
    sort_entries(&mut catalogue.underlyings);
}

fn minutes_only(kind: UnderlyingKind, name: &str) -> UnderlyingEntry {
    let exchange = exchange_of(kind, name);
    let held = match kind {
        UnderlyingKind::Index => "its option chain, which a replay and an ohlc run read",
        UnderlyingKind::Stock => {
            "its cash minutes in the EQUITY files, which a replay and an ohlc run read"
        }
    };
    let message = format!("the archive holds no day of {name}; FYERS's minute candles hold {held}");
    UnderlyingEntry {
        name: name.to_string(),
        kind: kind_name(kind),
        exchange: exchange.map(Exchange::name),
        derivatives_segment: exchange.map(Exchange::derivatives_segment),
        instruments: Vec::new(),
        untrusted_days: Vec::new(),
        unregistered_days: Vec::new(),
        backtestable: false,
        reasons: vec![Reason::new("minutes_only", None, message)],
        sources: vec![MINUTES],
        minute_instruments: run_reads(kind),
    }
}
