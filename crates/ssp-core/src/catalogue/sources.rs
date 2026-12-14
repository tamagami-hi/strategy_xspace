use crate::candles::calendar::stock_derivative_days;
use crate::catalogue::object::{Catalogue, Reason, UnderlyingEntry};
use crate::exchange::{Exchange, UnderlyingKind, exchange_of};
use std::path::Path;
use time::Date;

pub const SECONDS: &str = "seconds";
pub const MINUTES: &str = "minutes";
const INDEX: &str = "index";
const STOCK: &str = "stock";
const OPTIONS: &str = "options";
const FUTURES: &str = "futures";
const EQUITY: &str = "equity";
const CHAIN_HELD: &str = "its option chain, which an ohlc run reads";
const EQUITY_HELD: &str = "its cash minutes in the EQUITY files";
const READ_BY_BOTH: &str = "which a replay and an ohlc run read";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StockMinutes {
    pub name: String,
    pub derivatives: Vec<&'static str>,
}

pub fn stock_minutes(root: &Path, name: &str, holds: impl Fn(Date) -> bool) -> StockMinutes {
    let days = stock_derivative_days(root, name).unwrap_or_default();
    let held = [(OPTIONS, &days.chain), (FUTURES, &days.futures)];
    let derivatives = held
        .into_iter()
        .filter(|(_, dates)| dates.iter().any(|date| holds(*date)))
        .map(|(instrument, _)| instrument)
        .collect();
    StockMinutes {
        name: name.to_string(),
        derivatives,
    }
}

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
        mark_minutes(catalogue, UnderlyingKind::Index, name, vec![OPTIONS]);
    }
    sort_entries(&mut catalogue.underlyings);
}

pub fn with_stock_minutes(catalogue: &mut Catalogue, stocks: &[StockMinutes]) {
    for stock in stocks {
        let mut read = stock.derivatives.clone();
        read.push(EQUITY);
        mark_minutes(catalogue, UnderlyingKind::Stock, &stock.name, read);
    }
    sort_entries(&mut catalogue.underlyings);
}

fn kind_name(kind: UnderlyingKind) -> &'static str {
    match kind {
        UnderlyingKind::Index => INDEX,
        UnderlyingKind::Stock => STOCK,
    }
}

fn mark_minutes(
    catalogue: &mut Catalogue,
    kind: UnderlyingKind,
    name: &str,
    read: Vec<&'static str>,
) {
    let listed = catalogue
        .underlyings
        .iter_mut()
        .find(|entry| entry.kind == kind_name(kind) && entry.name == name);
    match listed {
        Some(entry) => {
            entry.sources.push(MINUTES);
            entry.minute_instruments = read;
        }
        None => catalogue.underlyings.push(minutes_only(kind, name, read)),
    }
}

fn held_text(kind: UnderlyingKind, read: &[&str]) -> String {
    if kind == UnderlyingKind::Index {
        return "its option chain, which a replay and an ohlc run read".to_string();
    }
    let both: Vec<&str> = read
        .iter()
        .filter_map(|instrument| match *instrument {
            FUTURES => Some("its futures"),
            EQUITY => Some(EQUITY_HELD),
            _ => None,
        })
        .collect();
    let both = format!("{}, {READ_BY_BOTH}", both.join(" and "));
    match read.contains(&OPTIONS) {
        true => format!("{CHAIN_HELD}, and {both}"),
        false => both,
    }
}

fn minutes_only(kind: UnderlyingKind, name: &str, read: Vec<&'static str>) -> UnderlyingEntry {
    let exchange = exchange_of(kind, name);
    let held = held_text(kind, &read);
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
        minute_instruments: read,
        option_expiries: Vec::new(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/catalogue/sources.rs"]
mod tests;
