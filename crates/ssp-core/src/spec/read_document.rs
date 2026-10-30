use super::document::{
    Capital, CapitalSource, Document, Entry, EntryTime, Kind, OnUnresolvedLeg, OverallLevel,
    OverallRisk, SCHEMA_VERSION, SelectionPrice, Session, Slippage, StrategyType, Timing,
    Underlying,
};
use super::issue::{Code, Pointer};
use super::json::Json;
use super::read::{Empty, Reader, Unbuilt, UseKind, unbuilt};
use super::read_filters::filters;
use super::read_legs::{check_on, leg_settings, legs};
use super::read_params::parameters;
use crate::archive::layout::Underlying as UnderlyingName;

pub const DOCUMENT_KEYS: [&str; 18] = [
    "schema_version",
    "name",
    "description",
    "kind",
    "underlying",
    "session",
    "strategy_type",
    "capital",
    "selection_price",
    "on_unresolved_leg",
    "parameters",
    "timing",
    "filters",
    "legs",
    "leg_settings",
    "overall_risk",
    "entry",
    "slippage",
];
pub const DOCUMENT_UNBUILT: [Unbuilt; 3] = [
    unbuilt("lazy_legs", Empty::List, "B5"),
    unbuilt("overall_reentry", Empty::Null, "B5"),
    unbuilt("exit_conditions", Empty::List, "B5"),
];
pub const OVERALL_RISK_UNBUILT: [Unbuilt; 5] = [
    unbuilt("target", Empty::Null, "B5"),
    unbuilt("trailing", Empty::Null, "B5"),
    unbuilt("lock_and_trail", Empty::Null, "B5"),
    unbuilt("daily_limits", Empty::Null, "B5"),
    unbuilt("hybrid_stop_loss", Empty::Null, "B5"),
];
pub const STRATEGY_TYPES_LATER: [(&str, &str); 2] = [("btst", "B4"), ("positional", "B4")];
pub const ENTRIES_LATER: [(&str, &str); 3] = [
    ("overall_momentum", "B5"),
    ("range_breakout", "B5"),
    ("condition", "B5"),
];
pub const MTM_PAISE: UseKind = UseKind::Integer {
    min: i64::MIN,
    max: i64::MAX,
};

pub fn document(reader: &mut Reader, json: &Json) -> Option<Document> {
    let root = Pointer::root();
    let fields = reader.object(json, &root, &DOCUMENT_KEYS, &DOCUMENT_UNBUILT)?;
    let schema_version = reader.field(&fields, "schema_version", schema_version);
    let name = reader.field(&fields, "name", Reader::string);
    let description = reader.field(&fields, "description", Reader::string);
    let kind = reader.field(&fields, "kind", |reader, value, path| {
        reader.choice(value, path, &[("builder", Kind::Builder)])
    });
    let underlying = reader.field(&fields, "underlying", underlying);
    let session = reader.field(&fields, "session", session);
    let strategy_type = reader.field(&fields, "strategy_type", strategy_type);
    let capital = reader.field(&fields, "capital", capital);
    let selection_price = reader.field(&fields, "selection_price", |reader, value, path| {
        reader.choice(
            value,
            path,
            &[("ltp", SelectionPrice::Ltp), ("mid", SelectionPrice::Mid)],
        )
    });
    let on_unresolved_leg = reader.field(&fields, "on_unresolved_leg", |reader, value, path| {
        reader.choice(
            value,
            path,
            &[
                ("skip_day", OnUnresolvedLeg::SkipDay),
                ("skip_leg", OnUnresolvedLeg::SkipLeg),
            ],
        )
    });
    let parameters = reader.field(&fields, "parameters", parameters);
    let timing = reader.field(&fields, "timing", timing);
    let filters = reader.field(&fields, "filters", filters);
    let legs = reader.field(&fields, "legs", legs);
    let leg_settings = reader.field(&fields, "leg_settings", leg_settings);
    let overall_risk = reader.field(&fields, "overall_risk", overall_risk);
    let entry = reader.field(&fields, "entry", entry);
    let slippage = reader.field(&fields, "slippage", slippage);
    Some(Document {
        schema_version: schema_version?,
        name: name?,
        description: description?,
        kind: kind?,
        underlying: underlying?,
        session: session?,
        strategy_type: strategy_type?,
        capital: capital?,
        selection_price: selection_price?,
        on_unresolved_leg: on_unresolved_leg?,
        parameters: parameters?,
        timing: timing?,
        filters: filters?,
        legs: legs?,
        leg_settings: leg_settings?,
        overall_risk: overall_risk?,
        entry: entry?,
        slippage: slippage?,
    })
}

fn schema_version(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<u32> {
    let supported = matches!(json, Json::Number(text) if text == "1");
    if !supported {
        let found = match json {
            Json::Number(text) => text.clone(),
            other => other.kind().to_string(),
        };
        let message =
            format!("schema_version {found} is not supported; this release reads {SCHEMA_VERSION}");
        reader.error(Code::SchemaVersion, path, message);
        return None;
    }
    Some(SCHEMA_VERSION)
}

fn underlying(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Underlying> {
    match reader.tag(json, path)? {
        "index" => {
            let fields = reader.object(json, path, &["type", "name"], &[])?;
            let value = reader.required(&fields, "name")?;
            let name = reader.string(value, &fields.at("name"))?;
            if UnderlyingName::from_name(&name).is_none() {
                let message = format!(
                    "{name} is not an index's name: capital letters and digits, 1 to 31 bytes"
                );
                reader.error(Code::Type, &fields.at("name"), message);
                return None;
            }
            Some(Underlying::Index { name })
        }
        "stock" => {
            let fields = reader.object(json, path, &["type", "symbol"], &[])?;
            let value = reader.required(&fields, "symbol")?;
            let symbol = reader.string(value, &fields.at("symbol"))?;
            if symbol.is_empty() {
                reader.error(
                    Code::Type,
                    &fields.at("symbol"),
                    "a stock's symbol is not empty",
                );
                return None;
            }
            Some(Underlying::Stock { symbol })
        }
        other => {
            reader.unknown_tag(path, other, &["index", "stock"], &[]);
            None
        }
    }
}

fn session(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Session> {
    let fields = reader.object(json, path, &["start", "end"], &[])?;
    let start = reader.required(&fields, "start");
    let end = reader.required(&fields, "end");
    let start = start.and_then(|value| reader.clock(value, &fields.at("start")));
    let end = end.and_then(|value| reader.clock(value, &fields.at("end")));
    Some(Session {
        start: start?,
        end: end?,
    })
}

fn strategy_type(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<StrategyType> {
    match reader.tag(json, path)? {
        "intraday" => {
            reader.object(json, path, &["type"], &[])?;
            Some(StrategyType::Intraday)
        }
        other => {
            reader.unknown_tag(path, other, &["intraday"], &STRATEGY_TYPES_LATER);
            None
        }
    }
}

fn capital(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Capital> {
    let fields = reader.object(json, path, &["source"], &[])?;
    let value = reader.required(&fields, "source")?;
    let source = reader.choice(value, &fields.at("source"), &[("run", CapitalSource::Run)])?;
    Some(Capital { source })
}

fn timing(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Timing> {
    let fields = reader.object(json, path, &["entry", "exit_time", "no_reentry_after"], &[])?;
    let entry = reader.required(&fields, "entry");
    let entry = entry.and_then(|value| entry_time(reader, value, &fields.at("entry")));
    let time = |reader: &mut Reader, key: &str| match reader.nullable(&fields, key)? {
        None => Some(None),
        Some(value) => reader
            .param_or(value, &fields.at(key), UseKind::Clock, Reader::clock)
            .map(Some),
    };
    let exit_time = time(reader, "exit_time");
    let no_reentry_after = time(reader, "no_reentry_after");
    Some(Timing {
        entry: entry?,
        exit_time: exit_time?,
        no_reentry_after: no_reentry_after?,
    })
}

fn entry_time(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<EntryTime> {
    let fields = reader.object(json, path, &["at", "between"], &[])?;
    match (fields.find("at"), fields.find("between")) {
        (Some(at), None) => reader
            .param_or(at, &fields.at("at"), UseKind::Clock, Reader::clock)
            .map(EntryTime::At),
        (None, Some(between)) => {
            let items = reader.list(between, &fields.at("between"))?;
            let [start, end] = items else {
                reader.error(Code::Type, &fields.at("between"), "between takes two times");
                return None;
            };
            let read = |reader: &mut Reader, item: &Json, index: usize| {
                let at = fields.at("between").index(index);
                reader.param_or(item, &at, UseKind::Clock, Reader::clock)
            };
            let (start, end) = (read(reader, start, 0), read(reader, end, 1));
            Some(EntryTime::Between([start?, end?]))
        }
        _ => {
            reader.error(Code::Type, path, "entry is either at or between");
            None
        }
    }
}

fn overall_risk(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Option<OverallRisk>> {
    if *json == Json::Null {
        return Some(None);
    }
    let fields = reader.object(
        json,
        path,
        &["stop_loss", "check_on"],
        &OVERALL_RISK_UNBUILT,
    )?;
    let stop = match reader.nullable(&fields, "stop_loss") {
        None => None,
        Some(None) => Some(None),
        Some(Some(value)) => overall_level(reader, value, &fields.at("stop_loss")).map(Some),
    };
    let found = reader.required(&fields, "check_on");
    let check = found.and_then(|value| check_on(reader, value, &fields.at("check_on")));
    Some(Some(OverallRisk {
        stop_loss: stop?,
        check_on: check?,
    }))
}

fn overall_level(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<OverallLevel> {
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
        other => {
            reader.unknown_tag(path, other, &["mtm"], &[("premium_pct", "B5")]);
            None
        }
    }
}

fn entry(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Entry> {
    match reader.tag(json, path)? {
        "at_time" => {
            reader.object(json, path, &["type"], &[])?;
            Some(Entry::AtTime)
        }
        other => {
            reader.unknown_tag(path, other, &["at_time"], &ENTRIES_LATER);
            None
        }
    }
}

fn slippage(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Slippage> {
    let fields = reader.object(json, path, &["pct_of_premium"], &[])?;
    let pct = match reader.nullable(&fields, "pct_of_premium")? {
        None => None,
        Some(value) => {
            let at = fields.at("pct_of_premium");
            Some(reader.param_or(value, &at, UseKind::Percent, Reader::percent)?)
        }
    };
    Some(Slippage {
        pct_of_premium: pct,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_document.rs"]
mod tests;
