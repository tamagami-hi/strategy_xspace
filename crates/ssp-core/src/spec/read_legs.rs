use super::document::{
    Action, CheckOn, FutureSlot, Instrument, Leg, LegLevel, LegRisk, LegSettings, Momentum,
    OptionSide, Reentry, ReentryKind, ReentryOn, Selection, SquareOff, StrikeRule,
};
use super::issue::{Code, Pointer};
use super::json::Json;
use super::read::{Empty, Reader, Unbuilt, UseKind, unbuilt};
use super::values::{ParamOr, Percent};

pub const LEG_KEYS: [&str; 8] = [
    "id",
    "instrument",
    "action",
    "lots",
    "strike",
    "risk",
    "reentry",
    "momentum",
];
pub const LEG_UNBUILT: [Unbuilt; 2] = [
    unbuilt("on_stop_loss", Empty::NoLazyLegs, "B5"),
    unbuilt("on_target", Empty::NoLazyLegs, "B5"),
];
pub const RISK_UNBUILT: [Unbuilt; 3] = [
    unbuilt("trailing", Empty::Null, "B5"),
    unbuilt("timed_trailing", Empty::Null, "B5"),
    unbuilt("lock_and_trail", Empty::Null, "B5"),
];
pub const SETTINGS_UNBUILT: [Unbuilt; 1] = [unbuilt("trail_to_breakeven", Empty::Null, "B5")];
pub const STRIKES_LATER: [(&str, &str); 8] = [
    ("premium_range", "B5"),
    ("closest_premium", "B5"),
    ("premium_gte", "B5"),
    ("premium_lte", "B5"),
    ("straddle_width", "B5"),
    ("closest_delta", "B5"),
    ("delta_range", "B5"),
    ("chain_pick", "B5"),
];
pub const LEVELS_LATER: [(&str, &str); 2] = [("premium", "B5"), ("expr_at_entry", "B5")];
pub const REENTRIES_LATER: [(&str, &str); 5] = [
    ("re_asap", "B5"),
    ("re_asap_reverse", "B5"),
    ("re_cost_reverse", "B5"),
    ("re_momentum", "B5"),
    ("re_momentum_reverse", "B5"),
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
    let fields = reader.object(json, path, &LEG_KEYS, &LEG_UNBUILT)?;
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
    Some(Leg {
        id: id?,
        instrument: instrument?,
        action: action?,
        lots: lots?,
        strike: strike?,
        risk: risk?,
        reentry: reentry?,
        momentum: momentum?,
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

fn strike(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<StrikeRule> {
    match reader.tag(json, path)? {
        "strike_type" => {
            let fields = reader.object(json, path, &["type", "selection"], &[])?;
            let text = reader.field(&fields, "selection", Reader::string)?;
            let selection = Selection::from_text(&text);
            if selection.is_none() {
                let message = format!("{text} is not ATM, ITM1 to ITM20 or OTM1 to OTM20");
                reader.error(Code::Type, &fields.at("selection"), message);
            }
            Some(StrikeRule::StrikeType {
                selection: selection?,
            })
        }
        "exact_strike" => {
            let fields = reader.object(json, path, &["type", "strike_paise"], &[])?;
            let paise = reader.field(&fields, "strike_paise", positive_paise)?;
            Some(StrikeRule::ExactStrike {
                strike_paise: paise,
            })
        }
        other => {
            reader.unknown_tag(
                path,
                other,
                &["strike_type", "exact_strike"],
                &STRIKES_LATER,
            );
            None
        }
    }
}

fn positive_paise(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ParamOr<i64>> {
    reader.param_or(json, path, POSITIVE_PAISE, |reader, value, path| {
        reader.integer(value, path, 1, i64::MAX)
    })
}

fn percent(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ParamOr<Percent>> {
    reader.param_or(json, path, UseKind::Percent, Reader::percent)
}

fn risk(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<LegRisk> {
    let fields = reader.object(
        json,
        path,
        &["stop_loss", "target", "check_on"],
        &RISK_UNBUILT,
    )?;
    let level = |reader: &mut Reader, key: &str| match reader.nullable(&fields, key)? {
        None => Some(None),
        Some(value) => leg_level(reader, value, &fields.at(key)).map(Some),
    };
    let stop_loss = level(reader, "stop_loss");
    let target = level(reader, "target");
    let check = reader.field(&fields, "check_on", check_on);
    Some(LegRisk {
        stop_loss: stop_loss?,
        target: target?,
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
        other => {
            reader.unknown_tag(path, other, &["pct", "points"], &LEVELS_LATER);
            None
        }
    }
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

fn reentry(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Reentry> {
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
    let kind = match reader.field(&fields, "type", Reader::string) {
        Some(text) if text == "re_cost" => Some(ReentryKind::ReCost),
        Some(text) => {
            reader.unknown_tag(path, &text, &["re_cost"], &REENTRIES_LATER);
            None
        }
        None => None,
    };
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
    let fields = reader.object(json, path, &["square_off"], &SETTINGS_UNBUILT)?;
    let square_off = reader.field(&fields, "square_off", |reader, value, path| {
        reader.choice(
            value,
            path,
            &[
                ("partial", SquareOff::Partial),
                ("complete", SquareOff::Complete),
            ],
        )
    })?;
    Some(LegSettings { square_off })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_legs.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/instruments.rs"]
mod instrument_tests;
