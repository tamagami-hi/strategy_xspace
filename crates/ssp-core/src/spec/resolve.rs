use super::document::{
    Document, EntryTime, Leg, LegLevel, Momentum, OverallLevel, OverallRisk, Reentry, StrategyType,
    StrikeRule,
};
use super::params::{clock_of, integer_of, percent_of};
use super::read_filters::MAX_DTE;
use super::values::{Clock, ParamOr, ParamValue, ParamValues, Percent};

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
    let mut resolved = document.clone();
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
    resolved.overall_risk = match &document.overall_risk {
        None => None,
        Some(risk) => Some(OverallRisk {
            stop_loss: match &risk.stop_loss {
                None => None,
                Some(OverallLevel::Mtm { value_paise }) => Some(OverallLevel::Mtm {
                    value_paise: fixed(value_paise, values, paise)?,
                }),
            },
            check_on: risk.check_on,
        }),
    };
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
        })
    };
    let mut resolved = leg.clone();
    resolved.lots = fixed(&leg.lots, values, count)?;
    resolved.strike = match &leg.strike {
        Some(StrikeRule::ExactStrike { strike_paise }) => Some(StrikeRule::ExactStrike {
            strike_paise: fixed(strike_paise, values, paise)?,
        }),
        rule => rule.clone(),
    };
    resolved.risk.stop_loss = level(&leg.risk.stop_loss)?;
    resolved.risk.target = level(&leg.risk.target)?;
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/resolve.rs"]
mod tests;
