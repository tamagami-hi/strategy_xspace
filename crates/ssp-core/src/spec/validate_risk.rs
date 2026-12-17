use super::decimal::PPB_OF_ONE;
use super::document::{Instrument, Leg, LegLevel, LegRisk, LockAndTrail, TrailStep};
use super::issue::{Code, Pointer};
use super::values::ParamOr;

const AT_ENTRY: &str =
    "a stop or target away from the entry is above 0; at 0 it exits at the entry";
const DELTA_RANGE: &str = "a delta level is above 0 and at most 1";
const DELTA_ON_OPTION: &str = "a delta level needs an option leg: a future or equity has no delta";
const DELTA_TRAILS: &str =
    "a delta stop does not trail: trailing and lock_and_trail move a premium or underlying stop";
const STEP_UNIT: &str = "a trailing step is in the stop's own unit: underlying points beside an underlying stop, pct or points of premium beside a premium stop";

fn literal<T: Copy>(value: &ParamOr<T>) -> Option<T> {
    value.literal()
}

fn not_above_zero(level: &LegLevel) -> bool {
    match level {
        LegLevel::Pct { value } => literal(value).is_some_and(|pct| pct.0 <= 0),
        LegLevel::Points { value_paise } | LegLevel::Underlying { value_paise } => {
            literal(value_paise).is_some_and(|paise| paise <= 0)
        }
        LegLevel::Premium { .. } | LegLevel::ExprAtEntry { .. } | LegLevel::Delta { .. } => false,
    }
}

fn delta_outside(level: &LegLevel) -> bool {
    let outside = |ppb: i64| ppb <= 0 || ppb > PPB_OF_ONE;
    matches!(level, LegLevel::Delta { value } if literal(value).is_some_and(|ratio| outside(ratio.0)))
}

fn step_not_above_zero(step: &TrailStep) -> bool {
    match step {
        TrailStep::Pct { value } => literal(value).is_some_and(|pct| pct.0 <= 0),
        TrailStep::Points { .. } | TrailStep::Underlying { .. } => false,
    }
}

fn step_off_unit(step: &TrailStep, stop: Option<&LegLevel>) -> bool {
    let on_underlying = matches!(step, TrailStep::Underlying { .. });
    match stop {
        Some(LegLevel::Underlying { .. }) => !on_underlying,
        Some(LegLevel::Delta { .. }) | None => false,
        Some(_) => on_underlying,
    }
}

pub(super) fn leg_risk(leg: &Leg, at: &Pointer, error: &mut impl FnMut(Code, Pointer, &str)) {
    let option = matches!(leg.instrument, Instrument::Option { .. });
    risk_rules(&leg.risk, option, at, error);
}

pub(super) fn risk_rules(
    risk: &LegRisk,
    option: bool,
    at: &Pointer,
    error: &mut impl FnMut(Code, Pointer, &str),
) {
    for (key, level) in [("stop_loss", &risk.stop_loss), ("target", &risk.target)] {
        let Some(level) = level else {
            continue;
        };
        if not_above_zero(level) {
            error(Code::Type, at.key(key), AT_ENTRY);
        }
        if delta_outside(level) {
            error(Code::Type, at.key(key).key("value"), DELTA_RANGE);
        }
        if level.on_delta() && !option {
            error(Code::Type, at.key(key), DELTA_ON_OPTION);
        }
    }
    trailing_rules(risk, at, error);
    if risk.timed_trailing.is_some() && risk.trailing.is_none() && risk.lock_and_trail.is_none() {
        let message = "timed_trailing delays trailing or lock_and_trail, and the leg has neither";
        error(Code::Type, at.key("timed_trailing"), message);
    }
    if let Some(lock) = &risk.lock_and_trail {
        lock_order(lock, at, error);
    }
}

fn trailing_rules(risk: &LegRisk, at: &Pointer, error: &mut impl FnMut(Code, Pointer, &str)) {
    let delta_stop = risk.stop_loss.as_ref().is_some_and(LegLevel::on_delta);
    if delta_stop {
        for (key, set) in [
            ("trailing", risk.trailing.is_some()),
            ("lock_and_trail", risk.lock_and_trail.is_some()),
        ] {
            if set {
                error(Code::Type, at.key(key), DELTA_TRAILS);
            }
        }
    }
    let Some(trailing) = &risk.trailing else {
        return;
    };
    if risk.stop_loss.is_none() {
        let message = "trailing moves the leg's stop, and the leg has none";
        error(Code::Type, at.key("trailing"), message);
    }
    for (key, step) in [("x", &trailing.x), ("y", &trailing.y)] {
        if step_not_above_zero(step) {
            error(
                Code::Type,
                at.key("trailing").key(key),
                "a trailing step is above 0",
            );
        }
        if step_off_unit(step, risk.stop_loss.as_ref()) {
            error(Code::Type, at.key("trailing").key(key), STEP_UNIT);
        }
    }
}

pub(super) fn lock_order(
    lock: &LockAndTrail,
    at: &Pointer,
    error: &mut impl FnMut(Code, Pointer, &str),
) {
    if literal(&lock.lock_profit_paise) > literal(&lock.lock_at_paise) {
        let message = "the profit locked is above the profit that locks it";
        error(
            Code::Type,
            at.key("lock_and_trail").key("lock_profit_paise"),
            message,
        );
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_risk_levels.rs"]
mod tests;
