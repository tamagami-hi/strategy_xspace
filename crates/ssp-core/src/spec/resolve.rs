use super::document::{
    Buffer, ChainPick, DailyLimits, Document, Entry, EntrySide, EntryTime, HybridStopLoss, Leg,
    LegLevel, LegStrike, LockAndTrail, Momentum, OverallLevel, OverallRisk, OverallTrailing,
    Reentry, StrategyType, StrikeRule, TimedTrailing, TrailStep, Trailing,
};
use super::params::{clock_of, integer_of, percent_of, ratio_of, span_of};
use super::read::Reader;
use super::read_document::document as read_document;
use super::read_filters::MAX_DTE;
use super::values::{Clock, ParamOr, ParamValue, ParamValues, Percent, Ratio, Span};

fn fixed<T: Copy>(
    value: &ParamOr<T>,
    values: &ParamValues,
    read: fn(&ParamValue) -> Option<T>,
) -> Option<ParamOr<T>> {
    value.resolve(values, read).map(ParamOr::Literal)
}

fn clock(value: &ParamValue) -> Option<Clock> {
    clock_of(value)
}

fn percent(value: &ParamValue) -> Option<Percent> {
    percent_of(value)
}

fn span(value: &ParamValue) -> Option<Span> {
    span_of(value)
}

fn ratio(value: &ParamValue) -> Option<Ratio> {
    ratio_of(value)
}

fn paise(value: &ParamValue) -> Option<i64> {
    integer_of(value, i64::MIN, i64::MAX)
}

fn count(value: &ParamValue) -> Option<u32> {
    integer_of(value, 1, i64::from(u32::MAX)).and_then(|count| u32::try_from(count).ok())
}

fn dte(value: &ParamValue) -> Option<i16> {
    integer_of(value, 0, MAX_DTE).and_then(|value| i16::try_from(value).ok())
}

fn optional<T: Copy>(
    value: &Option<ParamOr<T>>,
    values: &ParamValues,
    read: fn(&ParamValue) -> Option<T>,
) -> Option<Option<ParamOr<T>>> {
    match value {
        None => Some(None),
        Some(value) => fixed(value, values, read).map(Some),
    }
}

pub fn resolve(document: &Document, values: &ParamValues) -> Option<Document> {
    let Some(source) = &document.enum_source else {
        return fix_numbers(document, values);
    };
    let mut reader = Reader::with_values(values);
    let read = read_document(&mut reader, source)?;
    reader
        .issues
        .is_empty()
        .then(|| fix_numbers(&read, values))
        .flatten()
}

fn fix_numbers(document: &Document, values: &ParamValues) -> Option<Document> {
    let mut resolved = document.clone();
    for (name, value) in values {
        if let Some(parameter) = resolved.parameters.get_mut(name) {
            parameter.value = value.clone();
        }
    }
    resolved.strategy_type = match &document.strategy_type {
        StrategyType::Intraday => StrategyType::Intraday,
        StrategyType::Btst { exit_next_day_at } => StrategyType::Btst {
            exit_next_day_at: fixed(exit_next_day_at, values, clock)?,
        },
        StrategyType::Positional {
            entry_dte,
            exit_dte,
            exit_at,
        } => StrategyType::Positional {
            entry_dte: fixed(entry_dte, values, dte)?,
            exit_dte: fixed(exit_dte, values, dte)?,
            exit_at: fixed(exit_at, values, clock)?,
        },
    };
    resolved.timing.entry = match &document.timing.entry {
        EntryTime::At(at) => EntryTime::At(fixed(at, values, clock)?),
        EntryTime::Between([start, end]) => {
            EntryTime::Between([fixed(start, values, clock)?, fixed(end, values, clock)?])
        }
    };
    resolved.timing.exit_time = optional(&document.timing.exit_time, values, clock)?;
    resolved.timing.no_reentry_after = optional(&document.timing.no_reentry_after, values, clock)?;
    resolved.legs = document
        .legs
        .iter()
        .map(|leg| resolve_leg(leg, values))
        .collect::<Option<_>>()?;
    resolved.lazy_legs = document
        .lazy_legs
        .iter()
        .map(|leg| resolve_leg(leg, values))
        .collect::<Option<_>>()?;
    resolved.overall_risk = match &document.overall_risk {
        None => None,
        Some(risk) => Some(resolve_overall(risk, values)?),
    };
    resolved.overall_reentry = match &document.overall_reentry {
        None => None,
        Some(reentry) => Some(Reentry {
            max_count: fixed(&reentry.max_count, values, count)?,
            ..reentry.clone()
        }),
    };
    resolved.entry = resolve_entry(&document.entry, values)?;
    resolved.ruin_level = optional(&document.ruin_level, values, ratio)?;
    resolved.unfilled_entry_cancel_seconds =
        optional(&document.unfilled_entry_cancel_seconds, values, count)?;
    resolved.slippage.pct_of_premium =
        optional(&document.slippage.pct_of_premium, values, percent)?;
    Some(resolved)
}

fn resolve_leg(leg: &Leg, values: &ParamValues) -> Option<Leg> {
    let level = |level: &Option<LegLevel>| -> Option<Option<LegLevel>> {
        Some(match level {
            None => None,
            Some(LegLevel::Pct { value }) => Some(LegLevel::Pct {
                value: fixed(value, values, percent)?,
            }),
            Some(LegLevel::Points { value_paise }) => Some(LegLevel::Points {
                value_paise: fixed(value_paise, values, paise)?,
            }),
            Some(LegLevel::Premium { level_paise }) => Some(LegLevel::Premium {
                level_paise: fixed(level_paise, values, paise)?,
            }),
            Some(LegLevel::ExprAtEntry { expr, unit }) => Some(LegLevel::ExprAtEntry {
                expr: expr.clone(),
                unit: *unit,
            }),
            Some(LegLevel::Underlying { value_paise }) => Some(LegLevel::Underlying {
                value_paise: fixed(value_paise, values, paise)?,
            }),
            Some(LegLevel::Delta { value }) => Some(LegLevel::Delta {
                value: fixed(value, values, ratio)?,
            }),
        })
    };
    let step = |step: &TrailStep| -> Option<TrailStep> {
        Some(match step {
            TrailStep::Pct { value } => TrailStep::Pct {
                value: fixed(value, values, percent)?,
            },
            TrailStep::Points { value_paise } => TrailStep::Points {
                value_paise: fixed(value_paise, values, paise)?,
            },
            TrailStep::Underlying { value_paise } => TrailStep::Underlying {
                value_paise: fixed(value_paise, values, paise)?,
            },
        })
    };
    let mut resolved = leg.clone();
    resolved.lots = fixed(&leg.lots, values, count)?;
    resolved.strike = match &leg.strike {
        Some(strike) => Some(LegStrike {
            rule: resolve_strike(&strike.rule, values)?,
            min_premium_paise: optional(&strike.min_premium_paise, values, paise)?,
        }),
        None => None,
    };
    resolved.risk.stop_loss = level(&leg.risk.stop_loss)?;
    resolved.risk.target = level(&leg.risk.target)?;
    resolved.risk.trailing = match &leg.risk.trailing {
        None => None,
        Some(Trailing { x, y }) => Some(Trailing {
            x: step(x)?,
            y: step(y)?,
        }),
    };
    resolved.risk.timed_trailing = match &leg.risk.timed_trailing {
        None => None,
        Some(timed) => Some(TimedTrailing {
            start_after: fixed(&timed.start_after, values, span)?,
        }),
    };
    resolved.risk.lock_and_trail = match &leg.risk.lock_and_trail {
        None => None,
        Some(lock) => Some(resolve_lock(lock, values)?),
    };
    resolved.reentry = match &leg.reentry {
        None => None,
        Some(reentry) => Some(Reentry {
            max_count: fixed(&reentry.max_count, values, count)?,
            ..reentry.clone()
        }),
    };
    resolved.momentum = match &leg.momentum {
        None => None,
        Some(Momentum::PctUp { value }) => Some(Momentum::PctUp {
            value: fixed(value, values, percent)?,
        }),
        Some(Momentum::PctDown { value }) => Some(Momentum::PctDown {
            value: fixed(value, values, percent)?,
        }),
        Some(Momentum::PointsUp { value }) => Some(Momentum::PointsUp {
            value: fixed(value, values, paise)?,
        }),
        Some(Momentum::PointsDown { value }) => Some(Momentum::PointsDown {
            value: fixed(value, values, paise)?,
        }),
    };
    Some(resolved)
}

fn resolve_level(
    level: &Option<OverallLevel>,
    values: &ParamValues,
) -> Option<Option<OverallLevel>> {
    Some(match level {
        None => None,
        Some(OverallLevel::Mtm { value_paise }) => Some(OverallLevel::Mtm {
            value_paise: fixed(value_paise, values, paise)?,
        }),
        Some(OverallLevel::PremiumPct { value }) => Some(OverallLevel::PremiumPct {
            value: fixed(value, values, percent)?,
        }),
    })
}

fn resolve_overall(risk: &OverallRisk, values: &ParamValues) -> Option<OverallRisk> {
    let level = |level: &Option<OverallLevel>| resolve_level(level, values);
    Some(OverallRisk {
        stop_loss: level(&risk.stop_loss)?,
        target: level(&risk.target)?,
        trailing: match &risk.trailing {
            None => None,
            Some(trailing) => Some(OverallTrailing {
                x_paise: fixed(&trailing.x_paise, values, paise)?,
                y_paise: fixed(&trailing.y_paise, values, paise)?,
            }),
        },
        lock_and_trail: match &risk.lock_and_trail {
            None => None,
            Some(lock) => Some(resolve_lock(lock, values)?),
        },
        daily_limits: match &risk.daily_limits {
            None => None,
            Some(limits) => Some(DailyLimits {
                max_loss_paise: optional(&limits.max_loss_paise, values, paise)?,
                max_profit_paise: optional(&limits.max_profit_paise, values, paise)?,
            }),
        },
        hybrid_stop_loss: match &risk.hybrid_stop_loss {
            None => None,
            Some(hybrid) => Some(HybridStopLoss {
                activation_decay_percent: fixed(&hybrid.activation_decay_percent, values, percent)?,
                base_sl: fixed(&hybrid.base_sl, values, paise)?,
                hard_sl: fixed(&hybrid.hard_sl, values, paise)?,
                scaling_factor: optional(&hybrid.scaling_factor, values, paise)?,
                trail_distance_paise: optional(&hybrid.trail_distance_paise, values, paise)?,
                ..hybrid.clone()
            }),
        },
        check_on: risk.check_on,
    })
}

fn resolve_entry(entry: &Entry, values: &ParamValues) -> Option<Entry> {
    Some(match entry {
        Entry::AtTime => Entry::AtTime,
        Entry::OverallMomentum {
            on,
            direction,
            value_paise,
        } => Entry::OverallMomentum {
            on: *on,
            direction: *direction,
            value_paise: fixed(value_paise, values, paise)?,
        },
        Entry::RangeBreakout(rule) => {
            let mut resolved = rule.clone();
            resolved.range_days = optional(&rule.range_days, values, count)?;
            resolved.range_start = fixed(&rule.range_start, values, clock)?;
            resolved.range_end = fixed(&rule.range_end, values, clock)?;
            resolved.buffer = match &rule.buffer {
                Buffer::Points { value_paise } => Buffer::Points {
                    value_paise: fixed(value_paise, values, paise)?,
                },
                Buffer::Pct { value } => Buffer::Pct {
                    value: fixed(value, values, percent)?,
                },
            };
            Entry::RangeBreakout(resolved)
        }
        Entry::Condition { expr, max_entries } => Entry::Condition {
            expr: expr.clone(),
            max_entries: fixed(max_entries, values, count)?,
        },
        Entry::ConditionSides {
            max_entries,
            books,
            sides,
        } => Entry::ConditionSides {
            max_entries: fixed(max_entries, values, count)?,
            books: *books,
            sides: sides
                .iter()
                .map(|side| {
                    Some(EntrySide {
                        max_entries: optional(&side.max_entries, values, count)?,
                        stop_loss: resolve_level(&side.stop_loss, values)?,
                        ..side.clone()
                    })
                })
                .collect::<Option<_>>()?,
        },
    })
}

fn resolve_lock(lock: &LockAndTrail, values: &ParamValues) -> Option<LockAndTrail> {
    Some(LockAndTrail {
        lock_at_paise: fixed(&lock.lock_at_paise, values, paise)?,
        lock_profit_paise: fixed(&lock.lock_profit_paise, values, paise)?,
        trail_every_paise: fixed(&lock.trail_every_paise, values, paise)?,
        trail_by_paise: fixed(&lock.trail_by_paise, values, paise)?,
    })
}

fn resolve_strike(rule: &StrikeRule, values: &ParamValues) -> Option<StrikeRule> {
    let money = |value: &ParamOr<i64>| fixed(value, values, paise);
    let number = |value: &ParamOr<Ratio>| fixed(value, values, ratio);
    Some(match rule {
        StrikeRule::StrikeType { selection } => StrikeRule::StrikeType {
            selection: *selection,
        },
        StrikeRule::PremiumRange {
            lower_paise,
            upper_paise,
        } => StrikeRule::PremiumRange {
            lower_paise: money(lower_paise)?,
            upper_paise: money(upper_paise)?,
        },
        StrikeRule::ClosestPremium {
            target_paise,
            max_deviation_paise,
        } => StrikeRule::ClosestPremium {
            target_paise: money(target_paise)?,
            max_deviation_paise: optional(max_deviation_paise, values, paise)?,
        },
        StrikeRule::PremiumGte { threshold_paise } => StrikeRule::PremiumGte {
            threshold_paise: money(threshold_paise)?,
        },
        StrikeRule::PremiumLte { threshold_paise } => StrikeRule::PremiumLte {
            threshold_paise: money(threshold_paise)?,
        },
        StrikeRule::StraddleWidth {
            multiplier,
            direction,
        } => StrikeRule::StraddleWidth {
            multiplier: number(multiplier)?,
            direction: *direction,
        },
        StrikeRule::ClosestDelta { target } => StrikeRule::ClosestDelta {
            target: number(target)?,
        },
        StrikeRule::DeltaRange { lower, upper } => StrikeRule::DeltaRange {
            lower: number(lower)?,
            upper: number(upper)?,
        },
        StrikeRule::ExactStrike { strike_paise } => StrikeRule::ExactStrike {
            strike_paise: money(strike_paise)?,
        },
        StrikeRule::ChainPick { pick, picked_on } => StrikeRule::ChainPick {
            pick: match pick {
                ChainPick::Offset { steps } => ChainPick::Offset {
                    steps: money(steps)?,
                },
                ChainPick::Exact { strike_paise } => ChainPick::Exact {
                    strike_paise: money(strike_paise)?,
                },
            },
            picked_on: picked_on.clone(),
        },
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/resolve.rs"]
mod tests;
