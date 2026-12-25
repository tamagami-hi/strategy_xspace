use crate::archive::layout::{INDICES, Underlying};
use crate::calendar::days::IndexDay;
use crate::catalogue::judged::Judged;
use crate::catalogue::matrix::{
    EQUITY, FUTURES, Holdings, MatrixDays, SPOT, holdings, index_fno_instruments, stock_entry,
};
use crate::catalogue::object::{Catalogue, InstrumentEntry, RangeAsked, Reason, UnderlyingEntry};
use crate::catalogue::reasons::{charges, lots, no_days, no_session, span, unclassified};
use crate::catalogue::sources::{mark_seconds, sort_entries};
use crate::exchange::{Exchange, INDIA_VIX, UnderlyingKind, exchange_of};
use crate::scan::ScanIndex;
use crate::stand_ins::StandIns;
use crate::tables::{ChargeRow, InstrumentKind, LotSizeRow, Segment, SessionRow};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

const INDEX: &str = "index";
const OPTIONS: &str = "options";
const NIFTY: &str = "NIFTY";
const INSTRUMENT_ORDER: [&str; 4] = [SPOT, OPTIONS, FUTURES, EQUITY];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Query {
    pub from: Option<Date>,
    pub to: Option<Date>,
    pub include_untrusted_days: bool,
}

impl Query {
    pub fn holds(&self, date: Date) -> bool {
        self.from.is_none_or(|from| date >= from) && self.to.is_none_or(|to| date <= to)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Inputs<'a> {
    pub days: &'a [IndexDay],
    pub scans: &'a ScanIndex,
    pub matrix: &'a MatrixDays,
    pub lot_sizes: &'a [LotSizeRow],
    pub charges: &'a [ChargeRow],
    pub sessions: &'a [SessionRow],
}

pub fn build_catalogue(inputs: &Inputs<'_>, query: &Query, as_of_ts: u64) -> Catalogue {
    let mut by_underlying: BTreeMap<Underlying, Vec<&IndexDay>> = BTreeMap::new();
    for day in inputs.days {
        if query.holds(day.files.date) {
            by_underlying
                .entry(day.files.underlying)
                .or_default()
                .push(day);
        }
        by_underlying.entry(day.files.underlying).or_default();
    }
    let held = holdings(inputs.matrix, query);
    let mut underlyings: Vec<UnderlyingEntry> = by_underlying
        .iter_mut()
        .map(|(underlying, days)| {
            days.sort_by_key(|day| day.files.date);
            index_entry(inputs, query, *underlying, Some(days), &held)
        })
        .collect();
    for underlying in held.indices() {
        if !by_underlying.contains_key(&underlying) {
            underlyings.push(index_entry(inputs, query, underlying, None, &held));
        }
    }
    let nifty = Underlying::from_name(NIFTY).expect("NIFTY is an underlying's name");
    if let Some(days) = by_underlying.get(&nifty) {
        underlyings.push(india_vix(nifty, days));
    }
    for symbol in held.stocks() {
        underlyings.push(stock_entry(inputs, query, symbol, &held));
    }
    for entry in &mut underlyings {
        mark_seconds(entry);
    }
    sort_entries(&mut underlyings);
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
    days: Option<&[&IndexDay]>,
    held: &Holdings,
) -> UnderlyingEntry {
    let name = underlying.name();
    let exchange = exchange_of(UnderlyingKind::Index, name);
    let mut instruments = Vec::new();
    let (mut untrusted_days, mut unscanned_days) = (Vec::new(), Vec::new());
    let mut option_expiries = Vec::new();
    if let Some(days) = days {
        let expiries: BTreeSet<Date> = days.iter().filter_map(|day| day.expiry_date()).collect();
        option_expiries = expiries.into_iter().collect();
        let source = format!("{INDICES}/{name}");
        let trusted = days.iter().filter(|day| !day.axis_untrusted()).count() as u64;
        let judged = option_reasons(inputs, query, underlying, exchange, days, trusted);
        let mut spot = instrument(SPOT, &source, days);
        spot.canonical = Some(true);
        let mut options = instrument(OPTIONS, &source, days);
        options.trusted_days = Some(trusted);
        instruments.extend([spot, options.judged(judged)]);
        untrusted_days = dates(days, |day| day.axis_untrusted());
        unscanned_days = dates(days, |day| !inputs.scans.accepted(day.files.date, &source));
    }
    instruments.extend(index_fno_instruments(
        inputs, query, underlying, exchange, held,
    ));
    instruments.sort_by_key(|found| {
        let rank = INSTRUMENT_ORDER
            .iter()
            .position(|kind| *kind == found.instrument);
        (rank, found.source.clone())
    });
    let level = match exchange {
        None => vec![unclassified(name, None)],
        Some(_) => Vec::new(),
    };
    UnderlyingEntry {
        name: name.to_string(),
        kind: INDEX,
        exchange: exchange.map(Exchange::name),
        derivatives_segment: exchange.map(Exchange::derivatives_segment),
        untrusted_days,
        unscanned_days,
        backtestable: instruments
            .iter()
            .any(|found| found.backtestable == Some(true)),
        instruments,
        reasons: level,
        sources: Vec::new(),
        minute_instruments: Vec::new(),
        option_expiries,
        splits: Vec::new(),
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
        unscanned_days: Vec::new(),
        backtestable: false,
        reasons: vec![Reason::new("no_tradable_instrument", None, message)],
        sources: Vec::new(),
        minute_instruments: Vec::new(),
        option_expiries: Vec::new(),
        splits: Vec::new(),
    }
}

fn option_reasons(
    inputs: &Inputs<'_>,
    query: &Query,
    underlying: Underlying,
    exchange: Option<Exchange>,
    days: &[&IndexDay],
    trusted: u64,
) -> Judged {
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
        reasons.push(no_days(OPTIONS, name, from, to));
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
    let judged = Judged::refused(reasons);
    let Some(exchange) = exchange else {
        return judged;
    };
    let kind = InstrumentKind::IndexOption;
    let traded = days
        .iter()
        .filter(|day| query.include_untrusted_days || !day.axis_untrusted());
    let expiries = traded.clone().filter_map(|day| day.expiry_date());
    let listed = expiries.map(|expiry| (expiry, 0));
    let judged = judged.and(lots(OPTIONS, name, kind, listed, inputs.lot_sizes));
    let Some(date) = from else {
        return judged;
    };
    let dates = traded.map(|day| day.files.date);
    let session = no_session(OPTIONS, inputs.sessions, exchange, Segment::Fo, date);
    judged
        .and(charges(
            OPTIONS,
            inputs.charges,
            (exchange, kind),
            date,
            dates,
        ))
        .and(Judged::refused(session))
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
        stand_ins: StandIns::default(),
        bare_lots: None,
    }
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/catalogue/build_rows.rs"]
mod rows_tests;
