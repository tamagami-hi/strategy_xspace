use super::decimal::PPB_OF_ONE;
use super::document::{
    Document, EntryTime, Instrument, Leg, LegLevel, LegRisk, MAX_LEGS, Momentum, StrikeRule,
    TrailStep, Underlying,
};
use super::holding;
use super::issue::{Code, Issue, Pointer};
use super::json::parse;
use super::params::check_params;
use super::read::Reader;
use super::read_document::document;
use super::read_params::defaults;
use super::resolve::resolve;
use super::values::{ParamOr, Percent, Ratio};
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

pub fn dte_has_no_expiry(document: &Document) -> bool {
    let equity = |leg: &Leg| leg.instrument == Instrument::Equity;
    document.filters.dte.is_some() && !document.legs.is_empty() && document.legs.iter().all(equity)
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
    holding::times(document, &mut error);
    holding::warnings(document, &mut error);
    legs(document, &mut error);
    if dte_has_no_expiry(document) {
        error(
            Code::DteNoExpiry,
            root.key("filters").key("dte"),
            "an equity has no expiry, so this DTE filter cannot apply; a run may continue without it",
        );
    }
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
        match leg.instrument {
            Instrument::Option { .. } if leg.strike.is_none() => error(
                Code::Type,
                at.key("strike"),
                "an option leg needs a strike rule",
            ),
            Instrument::Future { .. } | Instrument::Equity if leg.strike.is_some() => error(
                Code::StrikeForNonOption,
                at.key("strike"),
                "a future or equity leg has no strike rule",
            ),
            _ => {}
        }
        if !stock {
            match leg.instrument {
                Instrument::Future { .. } => error(
                    Code::FuturesFrom,
                    at.key("instrument"),
                    "INDICES_FnO starts on 2026-08-10; earlier days have no index futures",
                ),
                Instrument::Equity => error(
                    Code::Type,
                    at.key("instrument"),
                    "an index has no equity leg; equity needs a stock underlying",
                ),
                Instrument::Option { .. } => {}
            }
        }
        if let Some(rule) = &leg.strike {
            strike_rule(rule, &at.key("strike"), error);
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
        leg_risk(&leg.risk, &at.key("risk"), error);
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

fn leg_risk(risk: &LegRisk, at: &Pointer, error: &mut impl FnMut(Code, Pointer, &str)) {
    if let Some(trailing) = &risk.trailing {
        if risk.stop_loss.is_none() {
            let message = "trailing moves the leg's stop, and the leg has none";
            error(Code::Type, at.key("trailing"), message);
        }
        for (key, step) in [("x", &trailing.x), ("y", &trailing.y)] {
            if matches!(step, TrailStep::Pct { value } if literal(value).is_some_and(|pct| pct.0 <= 0))
            {
                let message = "a trailing step is above 0";
                error(Code::Type, at.key("trailing").key(key), message);
            }
        }
    }
    if risk.timed_trailing.is_some() && risk.trailing.is_none() && risk.lock_and_trail.is_none() {
        let message = "timed_trailing delays trailing or lock_and_trail, and the leg has neither";
        error(Code::Type, at.key("timed_trailing"), message);
    }
    if let Some(lock) = &risk.lock_and_trail
        && literal(&lock.lock_profit_paise) > literal(&lock.lock_at_paise)
    {
        let message = "the profit locked is above the profit that locks it";
        error(
            Code::Type,
            at.key("lock_and_trail").key("lock_profit_paise"),
            message,
        );
    }
}

fn strike_rule(rule: &StrikeRule, at: &Pointer, error: &mut impl FnMut(Code, Pointer, &str)) {
    let above_one =
        |value: &ParamOr<Ratio>| literal(value).is_some_and(|ratio| ratio.0 > PPB_OF_ONE);
    match rule {
        StrikeRule::PremiumRange {
            lower_paise,
            upper_paise,
        } if literal(lower_paise) > literal(upper_paise) => {
            error(
                Code::Type,
                at.key("lower_paise"),
                "the range's lower price is above its upper",
            );
        }
        StrikeRule::ClosestDelta { target } if above_one(target) => {
            error(Code::Type, at.key("target"), "a delta is at most 1");
        }
        StrikeRule::DeltaRange { lower, upper } => {
            if above_one(upper) {
                error(Code::Type, at.key("upper"), "a delta is at most 1");
            }
            if literal(lower) > literal(upper) {
                error(
                    Code::Type,
                    at.key("lower"),
                    "the range's lower delta is above its upper",
                );
            }
        }
        _ => {}
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/validate.rs"]
mod tests;
