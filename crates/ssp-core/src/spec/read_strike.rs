use super::decimal::{date_of, time_of_day};
use super::document::{ChainPick, Direction, LegStrike, MIN_PREMIUM, Selection, StrikeRule};
use super::issue::{Code, Pointer};
use super::json::Json;
use super::read::{Fields, Reader, UseKind};
use super::read_legs::positive_paise;
use super::read_risk::whole_paise;
use super::values::{ParamOr, Ratio};

pub const STRIKES: [&str; 10] = [
    "strike_type",
    "premium_range",
    "closest_premium",
    "premium_gte",
    "premium_lte",
    "straddle_width",
    "closest_delta",
    "delta_range",
    "exact_strike",
    "chain_pick",
];
pub const STEPS: UseKind = UseKind::Integer {
    min: i32::MIN as i64,
    max: i32::MAX as i64,
};

pub fn strike(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<LegStrike> {
    let rule = rule(reader, json, path);
    let floor = min_premium(reader, json, path);
    Some(LegStrike {
        rule: rule?,
        min_premium_paise: floor?,
    })
}

fn min_premium(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Option<ParamOr<i64>>> {
    let Json::Object(members) = json else {
        return Some(None);
    };
    match members.iter().find(|(key, _)| key == MIN_PREMIUM) {
        None | Some((_, Json::Null)) => Some(None),
        Some((_, value)) => positive_paise(reader, value, &path.key(MIN_PREMIUM)).map(Some),
    }
}

fn rule_fields<'a>(
    reader: &mut Reader,
    json: &'a Json,
    path: &Pointer,
    keys: &[&str],
) -> Option<Fields<'a>> {
    let known: Vec<&str> = keys.iter().copied().chain([MIN_PREMIUM]).collect();
    reader.object(json, path, &known, &[])
}

fn rule(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<StrikeRule> {
    match reader.tag(json, path)? {
        "strike_type" => {
            let fields = rule_fields(reader, json, path, &["type", "selection"])?;
            let text = reader.field(&fields, "selection", |reader, value, path| {
                reader.chosen(value, path, &Selection::all())
            })?;
            let selection = Selection::from_text(&text);
            if selection.is_none() {
                let message = format!("{text} is not ATM, ITM1 to ITM20 or OTM1 to OTM20");
                reader.error(Code::Type, &fields.at("selection"), message);
            }
            Some(StrikeRule::StrikeType {
                selection: selection?,
            })
        }
        "premium_range" => {
            let keys = ["type", "lower_paise", "upper_paise"];
            let fields = rule_fields(reader, json, path, &keys)?;
            let lower = reader.field(&fields, "lower_paise", positive_paise);
            let upper = reader.field(&fields, "upper_paise", positive_paise);
            Some(StrikeRule::PremiumRange {
                lower_paise: lower?,
                upper_paise: upper?,
            })
        }
        "closest_premium" => {
            let keys = ["type", "target_paise", "max_deviation_paise"];
            let fields = rule_fields(reader, json, path, &keys)?;
            let target_paise = reader.field(&fields, "target_paise", positive_paise);
            let deviation = reader.optional(&fields, "max_deviation_paise", whole_paise);
            Some(StrikeRule::ClosestPremium {
                target_paise: target_paise?,
                max_deviation_paise: deviation?,
            })
        }
        "premium_gte" | "premium_lte" => {
            let tag = reader.tag(json, path)?;
            let gte = tag == "premium_gte";
            let fields = rule_fields(reader, json, path, &["type", "threshold_paise"])?;
            let threshold_paise = reader.field(&fields, "threshold_paise", positive_paise)?;
            Some(if gte {
                StrikeRule::PremiumGte { threshold_paise }
            } else {
                StrikeRule::PremiumLte { threshold_paise }
            })
        }
        "straddle_width" => {
            let fields = rule_fields(reader, json, path, &["type", "multiplier", "direction"])?;
            let multiplier = reader.field(&fields, "multiplier", ratio);
            let direction = reader.field(&fields, "direction", |reader, value, path| {
                reader.choice(
                    value,
                    path,
                    &[("up", Direction::Up), ("down", Direction::Down)],
                )
            });
            Some(StrikeRule::StraddleWidth {
                multiplier: multiplier?,
                direction: direction?,
            })
        }
        "closest_delta" => {
            let fields = rule_fields(reader, json, path, &["type", "target"])?;
            let target = reader.field(&fields, "target", ratio)?;
            Some(StrikeRule::ClosestDelta { target })
        }
        "delta_range" => {
            let fields = rule_fields(reader, json, path, &["type", "lower", "upper"])?;
            let lower = reader.field(&fields, "lower", ratio);
            let upper = reader.field(&fields, "upper", ratio);
            Some(StrikeRule::DeltaRange {
                lower: lower?,
                upper: upper?,
            })
        }
        "exact_strike" => {
            let fields = rule_fields(reader, json, path, &["type", "strike_paise"])?;
            let paise = reader.field(&fields, "strike_paise", positive_paise)?;
            Some(StrikeRule::ExactStrike {
                strike_paise: paise,
            })
        }
        "chain_pick" => chain_pick(reader, json, path),
        other => {
            reader.unknown_tag(path, other, &STRIKES, &[]);
            None
        }
    }
}

pub(super) fn ratio(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ParamOr<Ratio>> {
    reader.param_or(json, path, UseKind::Ratio, Reader::ratio)
}

fn steps(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ParamOr<i64>> {
    reader.param_or(json, path, STEPS, |reader, value, path| {
        reader.integer(value, path, i64::from(i32::MIN), i64::from(i32::MAX))
    })
}

fn chain_pick(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<StrikeRule> {
    let keys = ["type", "mode", "steps", "strike_paise", "picked_on"];
    let fields = rule_fields(reader, json, path, &keys)?;
    let mode = reader.field(&fields, "mode", |reader, value, path| {
        reader.choice(value, path, &[("offset", true), ("exact", false)])
    });
    let picked_on = reader.field(&fields, "picked_on", picked_on);
    let (needed, refused) = if mode? {
        ("steps", "strike_paise")
    } else {
        ("strike_paise", "steps")
    };
    if fields.find(refused).is_some() {
        let message = format!("{refused} is not a field of this mode");
        reader.error(Code::UnknownField, &fields.at(refused), message);
        return None;
    }
    let pick = if needed == "steps" {
        ChainPick::Offset {
            steps: reader.field(&fields, "steps", steps)?,
        }
    } else {
        ChainPick::Exact {
            strike_paise: reader.field(&fields, "strike_paise", positive_paise)?,
        }
    };
    Some(StrikeRule::ChainPick {
        pick,
        picked_on: picked_on?,
    })
}

fn picked_on(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<String> {
    let text = reader.string(json, path)?;
    let moment = text
        .split_once('T')
        .filter(|(date, clock)| date_of(date).is_some() && time_of_day(clock).is_some());
    if moment.is_none() {
        let message = format!("{text} is not a date and second YYYY-MM-DDTHH:MM:SS");
        reader.error(Code::Type, path, message);
        return None;
    }
    Some(text)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_strike.rs"]
mod tests;
