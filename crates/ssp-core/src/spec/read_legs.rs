use super::document::{
    Action, BreakevenMode, FutureSlot, Instrument, Leg, LegSettings, Momentum, OnEvent, OptionSide,
    Reentry, ReentryKind, ReentryOn, SquareOff, TrailToBreakeven,
};
use super::issue::{Code, Pointer};
use super::json::Json;
use super::read::{Reader, UseKind};
use super::read_risk::{percent, risk};
use super::read_strike::strike;
use super::values::ParamOr;

pub const LEG_KEYS: [&str; 10] = [
    "id",
    "instrument",
    "action",
    "lots",
    "strike",
    "risk",
    "reentry",
    "momentum",
    "on_stop_loss",
    "on_target",
];
pub const REENTRIES: [(&str, ReentryKind); 6] = [
    ("re_asap", ReentryKind::ReAsap),
    ("re_asap_reverse", ReentryKind::ReAsapReverse),
    ("re_cost", ReentryKind::ReCost),
    ("re_cost_reverse", ReentryKind::ReCostReverse),
    ("re_momentum", ReentryKind::ReMomentum),
    ("re_momentum_reverse", ReentryKind::ReMomentumReverse),
];
pub const LOTS: UseKind = UseKind::Integer {
    min: 1,
    max: u32::MAX as i64,
};
pub const POSITIVE_PAISE: UseKind = UseKind::Integer {
    min: 1,
    max: i64::MAX,
};

pub fn legs(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Vec<Leg>> {
    let items = reader.list(json, path)?;
    let read: Vec<Option<Leg>> = items
        .iter()
        .enumerate()
        .map(|(index, item)| leg(reader, item, &path.index(index)))
        .collect();
    read.into_iter().collect()
}

fn leg(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Leg> {
    let fields = reader.object(json, path, &LEG_KEYS, &[])?;
    let id = reader.field(&fields, "id", Reader::string);
    let instrument = reader.field(&fields, "instrument", instrument);
    let action = reader.field(&fields, "action", |reader, value, path| {
        reader.choice(value, path, &[("buy", Action::Buy), ("sell", Action::Sell)])
    });
    let lots = reader.field(&fields, "lots", |reader, value, path| {
        reader.param_or(value, path, LOTS, |reader, value, path| {
            reader
                .integer(value, path, 1, i64::from(u32::MAX))
                .and_then(|lots| u32::try_from(lots).ok())
        })
    });
    let strike = match reader.nullable(&fields, "strike") {
        None => None,
        Some(None) if matches!(instrument, Some(Instrument::Option { .. })) => {
            reader.error(
                Code::Type,
                &fields.at("strike"),
                "an option leg needs a strike rule",
            );
            None
        }
        Some(None) => Some(None),
        Some(Some(value)) => strike(reader, value, &fields.at("strike")).map(Some),
    };
    let risk = reader.field(&fields, "risk", risk);
    let reentry = match reader.nullable(&fields, "reentry") {
        None => None,
        Some(None) => Some(None),
        Some(Some(value)) => reentry(reader, value, &fields.at("reentry")).map(Some),
    };
    let momentum = match reader.nullable(&fields, "momentum") {
        None => None,
        Some(None) => Some(None),
        Some(Some(value)) => momentum(reader, value, &fields.at("momentum")).map(Some),
    };
    let on_stop_loss = reader.optional(&fields, "on_stop_loss", on_event);
    let on_target = reader.optional(&fields, "on_target", on_event);
    Some(Leg {
        id: id?,
        instrument: instrument?,
        action: action?,
        lots: lots?,
        strike: strike?,
        risk: risk?,
        reentry: reentry?,
        momentum: momentum?,
        on_stop_loss: on_stop_loss?.unwrap_or_default(),
        on_target: on_target?.unwrap_or_default(),
    })
}

fn on_event(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<OnEvent> {
    let fields = reader.object(json, path, &["open_lazy"], &[])?;
    let names = reader.optional(&fields, "open_lazy", |reader, value, path| {
        let items = reader.list(value, path)?;
        let read: Vec<Option<String>> = items
            .iter()
            .enumerate()
            .map(|(index, item)| reader.string(item, &path.index(index)))
            .collect();
        read.into_iter().collect::<Option<Vec<String>>>()
    })?;
    Some(OnEvent {
        open_lazy: names.unwrap_or_default(),
    })
}

fn instrument(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Instrument> {
    match reader.tag(json, path)? {
        "option" => {
            let fields = reader.object(json, path, &["type", "side"], &[])?;
            let side = reader.field(&fields, "side", |reader, value, path| {
                reader.choice(
                    value,
                    path,
                    &[("CE", OptionSide::Ce), ("PE", OptionSide::Pe)],
                )
            })?;
            Some(Instrument::Option { side })
        }
        "future" => {
            let fields = reader.object(json, path, &["type", "slot"], &[])?;
            let slot = reader.field(&fields, "slot", |reader, value, path| {
                reader.choice(
                    value,
                    path,
                    &[
                        ("current", FutureSlot::Current),
                        ("mid", FutureSlot::Mid),
                        ("far", FutureSlot::Far),
                    ],
                )
            })?;
            Some(Instrument::Future { slot })
        }
        "equity" => {
            reader.object(json, path, &["type"], &[])?;
            Some(Instrument::Equity)
        }
        other => {
            reader.unknown_tag(path, other, &["option", "future", "equity"], &[]);
            None
        }
    }
}

pub fn positive_paise(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ParamOr<i64>> {
    reader.param_or(json, path, POSITIVE_PAISE, |reader, value, path| {
        reader.integer(value, path, 1, i64::MAX)
    })
}

pub fn reentry(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Reentry> {
    let fields = reader.object(json, path, &["on", "type", "max_count"], &[])?;
    let on = reader.field(&fields, "on", |reader, value, path| {
        reader.choice(
            value,
            path,
            &[
                ("stop_loss", ReentryOn::StopLoss),
                ("target", ReentryOn::Target),
                ("both", ReentryOn::Both),
            ],
        )
    });
    let kind = reader
        .field(&fields, "type", Reader::string)
        .and_then(|text| {
            let found = REENTRIES.iter().find(|(name, _)| *name == text);
            if found.is_none() {
                let built = REENTRIES.map(|(name, _)| name);
                reader.unknown_tag(path, &text, &built, &[]);
            }
            found.map(|(_, kind)| *kind)
        });
    let max_count = reader.field(&fields, "max_count", |reader, value, path| {
        reader.param_or(value, path, LOTS, |reader, value, path| {
            reader
                .integer(value, path, 1, i64::from(u32::MAX))
                .and_then(|count| u32::try_from(count).ok())
        })
    });
    Some(Reentry {
        on: on?,
        kind: kind?,
        max_count: max_count?,
    })
}

fn momentum(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Momentum> {
    let tag = reader.tag(json, path)?;
    let fields = reader.object(json, path, &["type", "value"], &[])?;
    match tag {
        "pct_up" | "pct_down" => {
            let value = reader.field(&fields, "value", percent)?;
            Some(if tag == "pct_up" {
                Momentum::PctUp { value }
            } else {
                Momentum::PctDown { value }
            })
        }
        "points_up" | "points_down" => {
            let value = reader.field(&fields, "value", positive_paise)?;
            Some(if tag == "points_up" {
                Momentum::PointsUp { value }
            } else {
                Momentum::PointsDown { value }
            })
        }
        other => {
            let built = ["pct_up", "pct_down", "points_up", "points_down"];
            reader.unknown_tag(path, other, &built, &[]);
            None
        }
    }
}

pub fn leg_settings(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<LegSettings> {
    let keys = ["square_off", "trail_to_breakeven"];
    let fields = reader.object(json, path, &keys, &[])?;
    let square_off = reader.field(&fields, "square_off", |reader, value, path| {
        reader.choice(
            value,
            path,
            &[
                ("partial", SquareOff::Partial),
                ("complete", SquareOff::Complete),
            ],
        )
    });
    let trail_to_breakeven = reader.optional(&fields, "trail_to_breakeven", trail_to_breakeven);
    Some(LegSettings {
        square_off: square_off?,
        trail_to_breakeven: trail_to_breakeven?,
    })
}

fn trail_to_breakeven(
    reader: &mut Reader,
    json: &Json,
    path: &Pointer,
) -> Option<TrailToBreakeven> {
    let fields = reader.object(json, path, &["mode"], &[])?;
    let mode = reader.field(&fields, "mode", |reader, value, path| {
        reader.choice(
            value,
            path,
            &[
                ("all_legs", BreakevenMode::AllLegs),
                ("sl_legs_only", BreakevenMode::SlLegsOnly),
            ],
        )
    })?;
    Some(TrailToBreakeven { mode })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_legs.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/instruments.rs"]
mod instrument_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_reentries.rs"]
mod reentry_tests;
