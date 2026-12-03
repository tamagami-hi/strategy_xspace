use super::document::{
    DailyLimits, HybridMode, HybridStopLoss, OverallLevel, OverallRisk, OverallTrailing,
};
use super::issue::Pointer;
use super::json::Json;
use super::read::{Reader, UseKind};
use super::read_legs::positive_paise;
use super::read_risk::{check_on, lock_and_trail, percent};

pub const OVERALL_KEYS: [&str; 7] = [
    "stop_loss",
    "target",
    "trailing",
    "lock_and_trail",
    "daily_limits",
    "hybrid_stop_loss",
    "check_on",
];
pub const MTM_PAISE: UseKind = UseKind::Integer {
    min: i64::MIN,
    max: i64::MAX,
};

pub fn overall_risk(
    reader: &mut Reader,
    json: &Json,
    path: &Pointer,
) -> Option<Option<OverallRisk>> {
    if *json == Json::Null {
        return Some(None);
    }
    let fields = reader.object(json, path, &OVERALL_KEYS, &[])?;
    let stop = match reader.nullable(&fields, "stop_loss") {
        None => None,
        Some(None) => Some(None),
        Some(Some(value)) => overall_level(reader, value, &fields.at("stop_loss")).map(Some),
    };
    let target = reader.optional(&fields, "target", overall_level);
    let trailing = reader.optional(&fields, "trailing", overall_trailing);
    let lock = reader.optional(&fields, "lock_and_trail", lock_and_trail);
    let limits = reader.optional(&fields, "daily_limits", daily_limits);
    let hybrid = reader.optional(&fields, "hybrid_stop_loss", hybrid_stop_loss);
    let check = reader.field(&fields, "check_on", check_on);
    Some(Some(OverallRisk {
        stop_loss: stop?,
        target: target?,
        trailing: trailing?,
        lock_and_trail: lock?,
        daily_limits: limits?,
        hybrid_stop_loss: hybrid?,
        check_on: check?,
    }))
}

pub fn overall_level(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<OverallLevel> {
    match reader.tag(json, path)? {
        "mtm" => {
            let fields = reader.object(json, path, &["type", "value_paise"], &[])?;
            let value = reader.required(&fields, "value_paise")?;
            let at = fields.at("value_paise");
            let paise = reader.param_or(value, &at, MTM_PAISE, |reader, json, path| {
                reader.integer(json, path, i64::MIN, i64::MAX)
            })?;
            Some(OverallLevel::Mtm { value_paise: paise })
        }
        "premium_pct" => {
            let fields = reader.object(json, path, &["type", "value"], &[])?;
            let value = reader.field(&fields, "value", percent)?;
            Some(OverallLevel::PremiumPct { value })
        }
        other => {
            reader.unknown_tag(path, other, &["mtm", "premium_pct"], &[]);
            None
        }
    }
}

fn overall_trailing(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<OverallTrailing> {
    let fields = reader.object(json, path, &["x_paise", "y_paise"], &[])?;
    let x = reader.field(&fields, "x_paise", positive_paise);
    let y = reader.field(&fields, "y_paise", positive_paise);
    Some(OverallTrailing {
        x_paise: x?,
        y_paise: y?,
    })
}

fn daily_limits(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<DailyLimits> {
    let keys = ["max_loss_paise", "max_profit_paise"];
    let fields = reader.object(json, path, &keys, &[])?;
    let limit = |reader: &mut Reader, key: &str| match reader.nullable(&fields, key)? {
        None => Some(None),
        Some(value) => positive_paise(reader, value, &fields.at(key)).map(Some),
    };
    let loss = limit(reader, "max_loss_paise");
    let profit = limit(reader, "max_profit_paise");
    Some(DailyLimits {
        max_loss_paise: loss?,
        max_profit_paise: profit?,
    })
}

fn hybrid_stop_loss(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<HybridStopLoss> {
    let keys = [
        "mode",
        "activation_decay_percent",
        "base_sl",
        "hard_sl",
        "scaling_factor",
        "trail_down_with_profit",
        "trail_distance_paise",
    ];
    let fields = reader.object(json, path, &keys, &[])?;
    let mode = reader.field(&fields, "mode", |reader, value, path| {
        let modes = [
            ("protect_profit", HybridMode::ProtectProfit),
            ("cut_loss", HybridMode::CutLoss),
        ];
        reader.choice(value, path, &modes)
    });
    let activation = reader.field(&fields, "activation_decay_percent", percent);
    let base = reader.field(&fields, "base_sl", positive_paise);
    let hard = reader.field(&fields, "hard_sl", positive_paise);
    let scaling = reader.optional(&fields, "scaling_factor", positive_paise);
    let trail = reader.field(&fields, "trail_down_with_profit", Reader::boolean);
    let distance = reader.optional(&fields, "trail_distance_paise", positive_paise);
    Some(HybridStopLoss {
        mode: mode?,
        activation_decay_percent: activation?,
        base_sl: base?,
        hard_sl: hard?,
        scaling_factor: scaling?,
        trail_down_with_profit: trail?,
        trail_distance_paise: distance?,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_overall.rs"]
mod tests;
