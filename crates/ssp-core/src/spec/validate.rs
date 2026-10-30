use super::document::{Document, EntryTime, Instrument, LegLevel, MAX_LEGS, Momentum, Underlying};
use super::issue::{Code, Issue, Pointer};
use super::json::parse;
use super::params::check_params;
use super::read::Reader;
use super::read_document::document;
use super::read_params::defaults;
use super::resolve::resolve;
use super::values::{Clock, ParamOr, Percent};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Validation {
    pub document: Option<Document>,
    pub issues: Vec<Issue>,
}

impl Validation {
    pub fn valid(&self) -> bool {
        self.document.is_some() && self.issues.iter().all(Issue::is_warning)
    }
}

pub fn validate(text: &str) -> Validation {
    let json = match parse(text) {
        Ok(json) => json,
        Err(error) => {
            let message = format!(
                "not JSON: expected {} at byte {}",
                error.expected, error.offset
            );
            return Validation {
                document: None,
                issues: vec![Issue::new(Code::Type, &Pointer::root(), message)],
            };
        }
    };
    let mut reader = Reader::default();
    let read = document(&mut reader, &json);
    if let Some(read) = &read {
        check_params(&mut reader, &read.parameters);
    }
    let mut issues = reader.issues;
    let resolved = read
        .as_ref()
        .filter(|_| issues.is_empty())
        .and_then(|read| resolve(read, &defaults(&read.parameters)));
    if let Some(resolved) = &resolved {
        issues.extend(semantics(resolved));
    }
    let errors = issues.iter().any(|issue| !issue.is_warning());
    Validation {
        document: read.filter(|_| !errors),
        issues,
    }
}

fn literal<T: Copy>(value: &ParamOr<T>) -> Option<T> {
    value.literal()
}

pub fn semantics(document: &Document) -> Vec<Issue> {
    let mut issues = Vec::new();
    let mut error = |code: Code, path: Pointer, message: &str| {
        issues.push(Issue::new(code, &path, message));
    };
    let root = Pointer::root();
    let session = document.session;
    if session.start >= session.end {
        error(
            Code::Session,
            root.key("session"),
            "the session's start is not before its end",
        );
    }
    let timing = root.key("timing");
    let inside = |time: Clock| session.start <= time && time < session.end;
    let mut times: Vec<(Pointer, Clock)> = Vec::new();
    match &document.timing.entry {
        EntryTime::At(at) => {
            times.extend(literal(at).map(|at| (timing.key("entry").key("at"), at)))
        }
        EntryTime::Between([start, end]) => {
            let path = timing.key("entry").key("between");
            if let (Some(start), Some(end)) = (literal(start), literal(end)) {
                if start >= end {
                    error(
                        Code::TimeOrder,
                        path.clone(),
                        "the range's start is not before its end",
                    );
                }
                times.extend([(path.index(0), start), (path.index(1), end)]);
            }
        }
    }
    let exit = document.timing.exit_time.as_ref().and_then(literal);
    match exit {
        None => error(
            Code::TimeOrder,
            timing.key("exit_time"),
            "an intraday strategy needs its exit_time",
        ),
        Some(exit) => {
            for (path, time) in &times {
                if *time >= exit {
                    error(
                        Code::TimeOrder,
                        path.clone(),
                        "the entry is at or after exit_time",
                    );
                }
            }
            times.push((timing.key("exit_time"), exit));
        }
    }
    if let Some(after) = document.timing.no_reentry_after.as_ref().and_then(literal) {
        times.push((timing.key("no_reentry_after"), after));
    }
    for (path, time) in times {
        if !inside(time) {
            error(Code::TimeOrder, path, "the time is outside the session");
        }
    }
    legs(document, &mut error);
    match document.slippage.pct_of_premium.as_ref().and_then(literal) {
        None => error(
            Code::SlippageUnset,
            root.key("slippage").key("pct_of_premium"),
            "the slippage percentage is not set; it can be set on the result",
        ),
        Some(Percent(ppb)) if ppb < 0 => error(
            Code::Slippage,
            root.key("slippage").key("pct_of_premium"),
            "the slippage percentage is negative",
        ),
        Some(_) => {}
    }
    issues
}

fn legs(document: &Document, error: &mut impl FnMut(Code, Pointer, &str)) {
    let path = Pointer::root().key("legs");
    if document.legs.is_empty() {
        error(Code::NoLegs, path.clone(), "the strategy has no legs");
    }
    if document.legs.len() > MAX_LEGS {
        error(
            Code::TooManyLegs,
            path.clone(),
            "a strategy has at most 10 legs",
        );
    }
    let waits = matches!(document.timing.entry, EntryTime::At(_));
    let stock = matches!(document.underlying, Underlying::Stock { .. });
    let mut ids = BTreeSet::new();
    for (index, leg) in document.legs.iter().enumerate() {
        let at = path.index(index);
        if leg.id.is_empty() || !ids.insert(leg.id.as_str()) {
            error(
                Code::LegId,
                at.key("id"),
                "a leg's id is not empty and named once",
            );
        }
        if stock && matches!(leg.instrument, Instrument::Option { .. }) {
            error(
                Code::StockOption,
                at.key("instrument"),
                "the archive holds no stock options",
            );
        }
        if leg.momentum.is_some() && waits {
            let message = "a momentum entry waits, so timing.entry needs between, not at";
            error(Code::EntryWindow, at.key("momentum"), message);
        }
        let negative = |level: &Option<LegLevel>| matches!(level, Some(LegLevel::Pct { value }) if literal(value).is_some_and(|pct| pct.0 < 0));
        for (key, level) in [
            ("stop_loss", &leg.risk.stop_loss),
            ("target", &leg.risk.target),
        ] {
            if negative(level) {
                error(
                    Code::Type,
                    at.key("risk").key(key),
                    "a percentage of the entry is not negative",
                );
            }
        }
        let momentum = match &leg.momentum {
            Some(Momentum::PctUp { value } | Momentum::PctDown { value }) => literal(value),
            _ => None,
        };
        if momentum.is_some_and(|pct| pct.0 < 0) {
            error(
                Code::Type,
                at.key("momentum"),
                "a momentum percentage is not negative",
            );
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/validate.rs"]
mod tests;
