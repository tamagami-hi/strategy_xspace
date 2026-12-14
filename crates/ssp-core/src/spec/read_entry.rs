use super::document::{
    Books, BreakoutKind, BreakoutOpen, BreakoutSide, BreakoutSource, Buffer, Entry, EntrySide,
    ExitCondition, ExitScope, FutureSlot, MomentumMove, MomentumOn, RangeBreakout, RangeStop,
};
use super::issue::{Code, Pointer};
use super::json::Json;
use super::read::{Reader, UseKind};
use super::read_legs::{LOTS, positive_paise};
use super::read_overall::overall_level;
use super::read_risk::{check_on, percent, whole_paise};
use super::values::{Clock, ParamOr};

pub const BREAKOUT_KEYS: [&str; 12] = [
    "type",
    "kind",
    "range_days",
    "source",
    "range_start",
    "range_end",
    "breakout",
    "buffer",
    "on_high",
    "on_low",
    "stop_loss_at_range",
    "check_on",
];

pub fn entry(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Entry> {
    match reader.tag(json, path)? {
        "at_time" => {
            reader.object(json, path, &["type"], &[])?;
            Some(Entry::AtTime)
        }
        "overall_momentum" => {
            let keys = ["type", "on", "move", "value_paise"];
            let fields = reader.object(json, path, &keys, &[])?;
            let on = reader.field(&fields, "on", |reader, value, path| {
                reader.choice(
                    value,
                    path,
                    &[("combined_premium", MomentumOn::CombinedPremium)],
                )
            });
            let direction = reader.field(&fields, "move", |reader, value, path| {
                reader.choice(
                    value,
                    path,
                    &[
                        ("points_up", MomentumMove::PointsUp),
                        ("points_down", MomentumMove::PointsDown),
                    ],
                )
            });
            let value_paise = reader.field(&fields, "value_paise", positive_paise);
            Some(Entry::OverallMomentum {
                on: on?,
                direction: direction?,
                value_paise: value_paise?,
            })
        }
        "range_breakout" => breakout(reader, json, path).map(Entry::RangeBreakout),
        "condition" => {
            let fields = reader.object(json, path, &["type", "expr", "max_entries"], &[])?;
            let expr = reader.field(&fields, "expr", Reader::string);
            let max_entries = reader.field(&fields, "max_entries", count);
            Some(Entry::Condition {
                expr: expr?,
                max_entries: max_entries?,
            })
        }
        "condition_sides" => {
            let keys = ["type", "max_entries", "books", "sides"];
            let fields = reader.object(json, path, &keys, &[])?;
            let max_entries = reader.field(&fields, "max_entries", count);
            let books = reader.optional(&fields, "books", books);
            let sides = reader.field(&fields, "sides", entry_sides);
            Some(Entry::ConditionSides {
                max_entries: max_entries?,
                books: books?.unwrap_or_default(),
                sides: sides?,
            })
        }
        other => {
            let built = [
                "at_time",
                "overall_momentum",
                "range_breakout",
                "condition",
                "condition_sides",
            ];
            reader.unknown_tag(path, other, &built, &[]);
            None
        }
    }
}

fn entry_sides(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Vec<EntrySide>> {
    let items = reader.list(json, path)?;
    let read: Vec<Option<EntrySide>> = items
        .iter()
        .enumerate()
        .map(|(index, item)| entry_side(reader, item, &path.index(index)))
        .collect();
    read.into_iter().collect()
}

fn books(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Books> {
    let options = [("shared", Books::Shared), ("per_side", Books::PerSide)];
    reader.choice(json, path, &options)
}

fn entry_side(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<EntrySide> {
    let keys = [
        "expr",
        "open",
        "max_entries",
        "exit_conditions",
        "stop_loss",
    ];
    let fields = reader.object(json, path, &keys, &[])?;
    let expr = reader.field(&fields, "expr", Reader::string);
    let open = reader.field(&fields, "open", leg_ids);
    let max_entries = reader.optional(&fields, "max_entries", count);
    let exits = reader.optional(&fields, "exit_conditions", exit_conditions);
    let stop_loss = reader.optional(&fields, "stop_loss", overall_level);
    Some(EntrySide {
        expr: expr?,
        open: open?,
        max_entries: max_entries?,
        exit_conditions: exits?.unwrap_or_default(),
        stop_loss: stop_loss?,
    })
}

fn leg_ids(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Vec<String>> {
    let items = reader.list(json, path)?;
    let read: Vec<Option<String>> = items
        .iter()
        .enumerate()
        .map(|(index, item)| reader.string(item, &path.index(index)))
        .collect();
    read.into_iter().collect()
}

pub fn count(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ParamOr<u32>> {
    reader.param_or(json, path, LOTS, |reader, value, path| {
        reader
            .integer(value, path, 1, i64::from(u32::MAX))
            .and_then(|days| u32::try_from(days).ok())
    })
}

pub fn exit_conditions(
    reader: &mut Reader,
    json: &Json,
    path: &Pointer,
) -> Option<Vec<ExitCondition>> {
    let items = reader.list(json, path)?;
    let read: Vec<Option<ExitCondition>> = items
        .iter()
        .enumerate()
        .map(|(index, item)| exit_condition(reader, item, &path.index(index)))
        .collect();
    read.into_iter().collect()
}

fn exit_condition(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ExitCondition> {
    let fields = reader.object(json, path, &["expr", "exit"], &[])?;
    let expr = reader.field(&fields, "expr", Reader::string);
    let exit = reader.field(&fields, "exit", |reader, value, path| {
        reader.choice(value, path, &[("all", ExitScope::All)])
    });
    Some(ExitCondition {
        expr: expr?,
        exit: exit?,
    })
}

fn clock(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<ParamOr<Clock>> {
    reader.param_or(json, path, UseKind::Clock, Reader::clock)
}

fn breakout(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<RangeBreakout> {
    let fields = reader.object(json, path, &BREAKOUT_KEYS, &[])?;
    let kind = reader.field(&fields, "kind", |reader, value, path| {
        reader.choice(
            value,
            path,
            &[
                ("intraday", BreakoutKind::Intraday),
                ("btst", BreakoutKind::Btst),
                ("positional", BreakoutKind::Positional),
            ],
        )
    });
    let range_days = reader.optional(&fields, "range_days", count);
    let source = reader.field(&fields, "source", source);
    let range_start = reader.field(&fields, "range_start", clock);
    let range_end = reader.field(&fields, "range_end", clock);
    let side = reader.field(&fields, "breakout", |reader, value, path| {
        reader.choice(
            value,
            path,
            &[
                ("high", BreakoutSide::High),
                ("low", BreakoutSide::Low),
                ("either", BreakoutSide::Either),
            ],
        )
    });
    let buffer = reader.field(&fields, "buffer", buffer);
    let on_high = reader.field(&fields, "on_high", opens);
    let on_low = reader.field(&fields, "on_low", opens);
    let stop = match reader.nullable(&fields, "stop_loss_at_range") {
        None => None,
        Some(None) => Some(None),
        Some(Some(value)) => reader
            .choice(
                value,
                &fields.at("stop_loss_at_range"),
                &[("opposite_end", RangeStop::OppositeEnd)],
            )
            .map(Some),
    };
    let check = reader.field(&fields, "check_on", check_on);
    Some(RangeBreakout {
        kind: kind?,
        range_days: range_days?,
        source: source?,
        range_start: range_start?,
        range_end: range_end?,
        breakout: side?,
        buffer: buffer?,
        on_high: on_high?,
        on_low: on_low?,
        stop_loss_at_range: stop?,
        check_on: check?,
    })
}

fn source(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<BreakoutSource> {
    if *json == Json::String("spot".to_string()) {
        return Some(BreakoutSource::Spot);
    }
    if !matches!(json, Json::Object(_)) {
        let message = "source is spot, a future's slot or a leg";
        reader.error(Code::Type, path, message);
        return None;
    }
    let fields = reader.object(json, path, &["future", "leg"], &[])?;
    match (fields.find("future"), fields.find("leg")) {
        (Some(slot), None) => {
            let slots = [
                ("current", FutureSlot::Current),
                ("mid", FutureSlot::Mid),
                ("far", FutureSlot::Far),
            ];
            reader
                .choice(slot, &fields.at("future"), &slots)
                .map(BreakoutSource::Future)
        }
        (None, Some(leg)) => reader
            .string(leg, &fields.at("leg"))
            .map(BreakoutSource::Leg),
        _ => {
            let message = "source names a future's slot or a leg";
            reader.error(Code::Type, path, message);
            None
        }
    }
}

fn buffer(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Buffer> {
    match reader.tag(json, path)? {
        "points" => {
            let fields = reader.object(json, path, &["type", "value_paise"], &[])?;
            let value_paise = reader.field(&fields, "value_paise", whole_paise)?;
            Some(Buffer::Points { value_paise })
        }
        "pct" => {
            let fields = reader.object(json, path, &["type", "value"], &[])?;
            let value = reader.field(&fields, "value", percent)?;
            Some(Buffer::Pct { value })
        }
        other => {
            reader.unknown_tag(path, other, &["points", "pct"], &[]);
            None
        }
    }
}

fn opens(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<BreakoutOpen> {
    let fields = reader.object(json, path, &["open"], &[])?;
    let open = reader.field(&fields, "open", leg_ids)?;
    Some(BreakoutOpen { open })
}
