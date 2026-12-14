use super::decimal::{PPB_OF_ONE, PPB_PER_PERCENT};
use super::document::{
    Document, EntryTime, HybridMode, Instrument, Leg, LegLevel, LegRisk, LockAndTrail, MAX_LEGS,
    Momentum, OverallLevel, OverallRisk, StrikeRule, TrailStep, Underlying,
};
use super::expr_texts::{expression_issues, sweep_issues};
use super::holding;
use super::issue::{Code, Issue, Pointer};
use super::json::parse;
use super::params::check_params;
use super::read::Reader;
use super::read_document::document;
use super::read_params::defaults;
use super::resolve::resolve;
use super::validate_sweep::swept_limits;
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
    if let (Some(read), Some(resolved)) = (&read, &resolved) {
        issues.extend(semantics(resolved));
        let swept = swept_limits(read, &issues);
        issues.extend(swept);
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
    document.filters.dte.is_some()
        && document.every_leg().next().is_some()
        && document.every_leg().all(equity)
}

pub fn semantics(document: &Document) -> Vec<Issue> {
    let mut issues = field_rules(document);
    issues.extend(expression_issues(document));
    issues.extend(sweep_issues(document));
    issues
}

pub(super) fn field_rules(document: &Document) -> Vec<Issue> {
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
    if let Some(risk) = &document.overall_risk {
        overall_risk(risk, &root.key("overall_risk"), &mut error);
    }
    super::validate_entry::entry_rules(document, &mut error);
    super::validate_entry::skip_leg_hedges(document, &mut error);
    if document.overall_reentry.is_some() && document.overall_risk.is_none() {
        let message = "overall_reentry follows an overall exit, and there is no overall risk";
        error(Code::Type, root.key("overall_reentry"), message);
    }
    let ruin = document.ruin_level.as_ref().and_then(literal);
    if ruin.is_some_and(|Ratio(ppb)| ppb <= 0 || ppb > PPB_OF_ONE) {
        error(
            Code::Type,
            root.key("ruin_level"),
            "a ruin level is a fraction of the capital, above 0 and at most 1",
        );
    }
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
    let count = document.every_leg().count();
    if count == 0 {
        error(Code::NoLegs, path.clone(), "the strategy has no legs");
    }
    if count > MAX_LEGS {
        error(
            Code::TooManyLegs,
            path.clone(),
            "a strategy has at most 10 legs",
        );
    }
    let waits = matches!(document.timing.entry, EntryTime::At(_));
    let mut ids = BTreeSet::new();
    let lazy_path = Pointer::root().key("lazy_legs");
    let at_paths = document
        .legs
        .iter()
        .enumerate()
        .map(|(index, leg)| (leg, path.index(index)));
    let lazy_paths = document
        .lazy_legs
        .iter()
        .enumerate()
        .map(|(index, leg)| (leg, lazy_path.index(index)));
    for (leg, at) in at_paths.chain(lazy_paths) {
        if leg.id.is_empty() || !ids.insert(leg.id.as_str()) {
            error(
                Code::LegId,
                at.key("id"),
                "a leg's id is not empty and named once",
            );
        }
        leg_rules(document, leg, &at, error);
    }
    for (index, leg) in document.legs.iter().enumerate() {
        if leg.momentum.is_some() && waits {
            let message = "a momentum entry waits, so timing.entry needs between, not at";
            error(
                Code::EntryWindow,
                path.index(index).key("momentum"),
                message,
            );
        }
    }
}

fn leg_rules(
    document: &Document,
    leg: &Leg,
    at: &Pointer,
    error: &mut impl FnMut(Code, Pointer, &str),
) {
    let stock = matches!(document.underlying, Underlying::Stock { .. });
    for (key, event) in [
        ("on_stop_loss", &leg.on_stop_loss),
        ("on_target", &leg.on_target),
    ] {
        for (index, name) in event.open_lazy.iter().enumerate() {
            if document.lazy_index(name).is_none() {
                let path = at.key(key).key("open_lazy").index(index);
                error(Code::LegId, path, "open_lazy names a lazy leg");
            }
        }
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
    for (key, level) in [
        ("stop_loss", &leg.risk.stop_loss),
        ("target", &leg.risk.target),
    ] {
        if not_above_zero(level) {
            error(
                Code::Type,
                at.key("risk").key(key),
                "a stop or target away from the entry is above 0; at 0 it exits at the entry",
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

fn not_above_zero(level: &Option<LegLevel>) -> bool {
    match level {
        Some(LegLevel::Pct { value }) => literal(value).is_some_and(|pct| pct.0 <= 0),
        Some(LegLevel::Points { value_paise }) => {
            literal(value_paise).is_some_and(|paise| paise <= 0)
        }
        _ => false,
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
    if let Some(lock) = &risk.lock_and_trail {
        lock_order(lock, at, error);
    }
}

fn lock_order(lock: &LockAndTrail, at: &Pointer, error: &mut impl FnMut(Code, Pointer, &str)) {
    if literal(&lock.lock_profit_paise) > literal(&lock.lock_at_paise) {
        let message = "the profit locked is above the profit that locks it";
        error(
            Code::Type,
            at.key("lock_and_trail").key("lock_profit_paise"),
            message,
        );
    }
}

pub(super) fn premium_not_above_zero(level: &OverallLevel) -> bool {
    matches!(level, OverallLevel::PremiumPct { value } if literal(value).is_some_and(|pct| pct.0 <= 0))
}

pub(super) const MTM_STOP_ABOVE_ZERO: &str = "an mtm stop is the loss to stop at, so 0 or below: above 0 it fires as soon as the strategy enters";

pub(super) fn mtm_stop_above_zero(level: &OverallLevel) -> bool {
    matches!(level, OverallLevel::Mtm { value_paise } if literal(value_paise).is_some_and(|paise| paise > 0))
}

fn overall_risk(risk: &OverallRisk, at: &Pointer, error: &mut impl FnMut(Code, Pointer, &str)) {
    for (key, level) in [("stop_loss", &risk.stop_loss), ("target", &risk.target)] {
        if level.as_ref().is_some_and(premium_not_above_zero) {
            let message = "a percentage of the combined premium is above 0";
            error(Code::Type, at.key(key).key("value"), message);
        }
    }
    if risk.stop_loss.as_ref().is_some_and(mtm_stop_above_zero) {
        let path = at.key("stop_loss").key("value_paise");
        error(Code::Type, path, MTM_STOP_ABOVE_ZERO);
    }
    if matches!(&risk.target, Some(OverallLevel::Mtm { value_paise }) if literal(value_paise).is_some_and(|paise| paise <= 0))
    {
        let message = "an overall target is a profit, above 0";
        error(Code::Type, at.key("target").key("value_paise"), message);
    }
    if risk.trailing.is_some() && risk.stop_loss.is_none() {
        let message = "trailing moves the overall stop, and there is none";
        error(Code::Type, at.key("trailing"), message);
    }
    if let Some(lock) = &risk.lock_and_trail {
        lock_order(lock, at, error);
    }
    if let Some(hybrid) = &risk.hybrid_stop_loss {
        let at = at.key("hybrid_stop_loss");
        let percent = literal(&hybrid.activation_decay_percent).map(|percent| percent.0);
        if percent.is_some_and(|ppb| ppb <= 0 || ppb > 100 * PPB_PER_PERCENT) {
            let message = "activation_decay_percent is above 0 and at most 100";
            error(Code::Type, at.key("activation_decay_percent"), message);
        }
        if hybrid.mode == HybridMode::CutLoss && hybrid.scaling_factor.is_none() {
            let message = "cut_loss needs scaling_factor, the paise of premium per point of rise";
            error(Code::Type, at.key("scaling_factor"), message);
        }
        if hybrid.trail_down_with_profit && hybrid.trail_distance_paise.is_none() {
            let message = "trailing needs trail_distance_paise, how far above the premium";
            error(Code::Type, at.key("trail_distance_paise"), message);
        }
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
