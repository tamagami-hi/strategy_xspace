use super::document::{ChainPick, StrikeRule};
use super::resolve::{fixed, optional, paise, ratio};
use super::values::{ParamOr, ParamValues, Ratio};

pub(super) fn resolve_strike(rule: &StrikeRule, values: &ParamValues) -> Option<StrikeRule> {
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
