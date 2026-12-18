use super::document::{
    Capital, CapitalSource, DecisionBars, Document, DteBasis, EntryTime, Kind, OnUnresolvedLeg,
    OneAtATime, OneAtATimePick, SCHEMA_VERSION, SelectionPrice, Session, Slippage, Timing,
    Underlying,
};
use super::holding::read as strategy_type;
use super::issue::{Code, Pointer};
use super::json::Json;
use super::read::{Reader, UseKind};
use super::read_entry::{count, entry, exit_conditions};
use super::read_filters::filters;
use super::read_legs::{leg_settings, legs, reentry};
use super::read_overall::overall_risk;
use super::read_params::parameters;
use super::read_strike::ratio;
use crate::archive::layout::Underlying as UnderlyingName;
use std::sync::Arc;

pub const DOCUMENT_KEYS: [&str; 25] = [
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
    "unfilled_entry_cancel_seconds",
    "parameters",
    "timing",
    "filters",
    "legs",
    "lazy_legs",
    "leg_settings",
    "overall_risk",
    "overall_reentry",
    "entry",
    "exit_conditions",
    "slippage",
    "ruin_level",
    "dte_basis",
    "one_at_a_time",
];
pub fn document(reader: &mut Reader, json: &Json) -> Option<Document> {
    let root = Pointer::root();
    let fields = reader.object(json, &root, &DOCUMENT_KEYS, &[])?;
    let parameters = reader.field(&fields, "parameters", parameters);
    if let Some(parameters) = &parameters {
        reader.declare(parameters);
    }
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
    let unfilled_entry_cancel_seconds =
        reader.optional(&fields, "unfilled_entry_cancel_seconds", count);
    let timing = reader.field(&fields, "timing", timing);
    let filters = reader.field(&fields, "filters", filters);
    let lazy_legs = reader.optional(&fields, "lazy_legs", legs);
    let legs = reader.field(&fields, "legs", legs);
    let leg_settings = reader.field(&fields, "leg_settings", leg_settings);
    let overall_risk = reader.field(&fields, "overall_risk", overall_risk);
    let overall_reentry = reader.optional(&fields, "overall_reentry", reentry);
    let entry = reader.field(&fields, "entry", entry);
    let exit_conditions = reader.optional(&fields, "exit_conditions", exit_conditions);
    let slippage = reader.field(&fields, "slippage", slippage);
    let ruin_level = reader.optional(&fields, "ruin_level", ratio);
    let dte_basis = reader.optional(&fields, "dte_basis", |reader, value, path| {
        reader.choice(
            value,
            path,
            &[
                ("calendar", DteBasis::Calendar),
                ("session", DteBasis::Session),
            ],
        )
    });
    let one_at_a_time = reader.optional(&fields, "one_at_a_time", one_at_a_time);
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
        unfilled_entry_cancel_seconds: unfilled_entry_cancel_seconds?,
        parameters: parameters?,
        timing: timing?,
        filters: filters?,
        legs: legs?,
        lazy_legs: lazy_legs?.unwrap_or_default(),
        leg_settings: leg_settings?,
        overall_risk: overall_risk?,
        overall_reentry: overall_reentry?,
        entry: entry?,
        exit_conditions: exit_conditions?.unwrap_or_default(),
        slippage: slippage?,
        ruin_level: ruin_level?,
        dte_basis: dte_basis?,
        one_at_a_time: one_at_a_time?,
        enum_source: (!reader.choices.is_empty()).then(|| Arc::new(json.clone())),
    })
}

fn one_at_a_time(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<OneAtATime> {
    let fields = reader.object(json, path, &["pick", "max_entries"], &[])?;
    let pick = reader.field(&fields, "pick", |reader, value, path| {
        let picks = [("highest_premium", OneAtATimePick::HighestPremium)];
        reader.choice(value, path, &picks)
    });
    let max_entries = reader.field(&fields, "max_entries", count);
    Some(OneAtATime {
        pick: pick?,
        max_entries: max_entries?,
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

fn capital(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Capital> {
    let fields = reader.object(json, path, &["source"], &[])?;
    let value = reader.required(&fields, "source")?;
    let source = reader.choice(value, &fields.at("source"), &[("run", CapitalSource::Run)])?;
    Some(Capital { source })
}

fn timing(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Timing> {
    let keys = ["entry", "exit_time", "no_reentry_after", "decide_on_bars"];
    let fields = reader.object(json, path, &keys, &[])?;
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
    let decide_on_bars = reader.optional(&fields, "decide_on_bars", |reader, value, path| {
        reader.choice(value, path, &DecisionBars::CHOICES)
    });
    Some(Timing {
        entry: entry?,
        exit_time: exit_time?,
        no_reentry_after: no_reentry_after?,
        decide_on_bars: decide_on_bars?,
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/holding.rs"]
mod holding_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_entries.rs"]
mod entry_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/ruin_level.rs"]
mod ruin_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/dte_basis.rs"]
mod dte_basis_tests;
