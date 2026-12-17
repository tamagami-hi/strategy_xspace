use super::document::{
    CheckOn, LegLevel, LegRisk, LevelUnit, LockAndTrail, TimedTrailing, TrailStep, Trailing,
};
use super::issue::{Code, Pointer};
use super::json::Json;
use super::read::{Reader, UseKind};
use super::read_legs::positive_paise;
use super::read_strike::ratio;
use super::values::{ParamOr, Percent};

pub const RISK_KEYS: [&str; 6] = [
    "stop_loss",
    "target",
    "trailing",
    "timed_trailing",
    "lock_and_trail",
    "check_on",
];
pub const WHOLE_PAISE: UseKind = UseKind::Integer {
    min: 0,
    max: i64::MAX,
};

pub fn percent(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ParamOr<Percent>> {
    reader.param_or(json, path, UseKind::Percent, Reader::percent)
}

pub fn risk(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<LegRisk> {
    let fields = reader.object(json, path, &RISK_KEYS, &[])?;
    let level = |reader: &mut Reader, key: &str| match reader.nullable(&fields, key)? {
        None => Some(None),
        Some(value) => leg_level(reader, value, &fields.at(key)).map(Some),
    };
    let stop_loss = level(reader, "stop_loss");
    let target = level(reader, "target");
    let trailing = reader.optional(&fields, "trailing", trailing);
    let timed_trailing = reader.optional(&fields, "timed_trailing", timed_trailing);
    let lock_and_trail = reader.optional(&fields, "lock_and_trail", lock_and_trail);
    let check = reader.field(&fields, "check_on", check_on);
    Some(LegRisk {
        stop_loss: stop_loss?,
        target: target?,
        trailing: trailing?,
        timed_trailing: timed_trailing?,
        lock_and_trail: lock_and_trail?,
        check_on: check?,
    })
}

fn leg_level(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<LegLevel> {
    match reader.tag(json, path)? {
        "pct" => {
            let fields = reader.object(json, path, &["type", "value"], &[])?;
            let value = reader.field(&fields, "value", percent)?;
            Some(LegLevel::Pct { value })
        }
        "points" => {
            let fields = reader.object(json, path, &["type", "value_paise"], &[])?;
            let value_paise = reader.field(&fields, "value_paise", positive_paise)?;
            Some(LegLevel::Points { value_paise })
        }
        "premium" => {
            let fields = reader.object(json, path, &["type", "level_paise"], &[])?;
            let level_paise = reader.field(&fields, "level_paise", positive_paise)?;
            Some(LegLevel::Premium { level_paise })
        }
        "expr_at_entry" => {
            let fields = reader.object(json, path, &["type", "expr", "as"], &[])?;
            let expr = reader.field(&fields, "expr", Reader::string);
            let unit = reader.field(&fields, "as", |reader, value, path| {
                reader.choice(value, path, &[("points", LevelUnit::Points)])
            });
            Some(LegLevel::ExprAtEntry {
                expr: expr?,
                unit: unit?,
            })
        }
        "underlying" => {
            let fields = reader.object(json, path, &["type", "value_paise"], &[])?;
            let value_paise = reader.field(&fields, "value_paise", positive_paise)?;
            Some(LegLevel::Underlying { value_paise })
        }
        "delta" => {
            let fields = reader.object(json, path, &["type", "value"], &[])?;
            let value = reader.field(&fields, "value", ratio)?;
            Some(LegLevel::Delta { value })
        }
        other => {
            reader.unknown_tag(path, other, &LEVEL_TYPES, &[]);
            None
        }
    }
}

pub const LEVEL_TYPES: [&str; 6] = [
    "pct",
    "points",
    "premium",
    "expr_at_entry",
    "underlying",
    "delta",
];

fn trailing(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Trailing> {
    let fields = reader.object(json, path, &["x", "y"], &[])?;
    let x = reader.field(&fields, "x", trail_step);
    let y = reader.field(&fields, "y", trail_step);
    Some(Trailing { x: x?, y: y? })
}

fn trail_step(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<TrailStep> {
    match reader.tag(json, path)? {
        "pct" => {
            let fields = reader.object(json, path, &["type", "value"], &[])?;
            let value = reader.field(&fields, "value", percent)?;
            Some(TrailStep::Pct { value })
        }
        "points" => {
            let fields = reader.object(json, path, &["type", "value_paise"], &[])?;
            let value_paise = reader.field(&fields, "value_paise", positive_paise)?;
            Some(TrailStep::Points { value_paise })
        }
        "underlying" => {
            let fields = reader.object(json, path, &["type", "value_paise"], &[])?;
            let value_paise = reader.field(&fields, "value_paise", positive_paise)?;
            Some(TrailStep::Underlying { value_paise })
        }
        other => {
            reader.unknown_tag(path, other, &["pct", "points", "underlying"], &[]);
            None
        }
    }
}

fn timed_trailing(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<TimedTrailing> {
    let fields = reader.object(json, path, &["start_after"], &[])?;
    let start_after = reader.field(&fields, "start_after", |reader, value, path| {
        reader.param_or(value, path, UseKind::Span, Reader::span)
    })?;
    Some(TimedTrailing { start_after })
}

pub fn whole_paise(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ParamOr<i64>> {
    reader.param_or(json, path, WHOLE_PAISE, |reader, value, path| {
        reader.integer(value, path, 0, i64::MAX)
    })
}

pub fn lock_and_trail(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<LockAndTrail> {
    let keys = [
        "lock_at_paise",
        "lock_profit_paise",
        "trail_every_paise",
        "trail_by_paise",
    ];
    let fields = reader.object(json, path, &keys, &[])?;
    let lock_at = reader.field(&fields, "lock_at_paise", positive_paise);
    let lock_profit = reader.field(&fields, "lock_profit_paise", whole_paise);
    let trail_every = reader.field(&fields, "trail_every_paise", positive_paise);
    let trail_by = reader.field(&fields, "trail_by_paise", positive_paise);
    Some(LockAndTrail {
        lock_at_paise: lock_at?,
        lock_profit_paise: lock_profit?,
        trail_every_paise: trail_every?,
        trail_by_paise: trail_by?,
    })
}

pub fn check_on(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<CheckOn> {
    let check = match reader.tag(json, path)? {
        "ltp" => CheckOn::Ltp,
        "touch" => CheckOn::Touch,
        "candle_close" => {
            let fields = reader.object(json, path, &["type", "timeframe"], &[])?;
            let name = reader.field(&fields, "timeframe", Reader::string)?;
            let timeframe = super::series::BarTimeframe::from_name(&name);
            if timeframe.is_none() {
                reader.error(
                    Code::Type,
                    &fields.at("timeframe"),
                    format!("unknown candle_close timeframe {name}"),
                );
            }
            return timeframe.map(|timeframe| CheckOn::CandleClose { timeframe });
        }
        other => {
            reader.unknown_tag(path, other, &["ltp", "touch", "candle_close"], &[]);
            return None;
        }
    };
    reader.object(json, path, &["type"], &[])?;
    Some(check)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_risk.rs"]
mod tests;
