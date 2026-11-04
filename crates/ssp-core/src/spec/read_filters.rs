use super::decimal::date_of;
use super::document::Filters;
use super::issue::{Code, Pointer};
use super::json::Json;
use super::read::Reader;
use super::regimes::labels_of;
use crate::archive::layout::Underlying;
use crate::exchange::INDIA_VIX;
use crate::results::settings::{DayOfWeek, VixAt, VixFilter, VixOp};
use std::collections::BTreeMap;
use time::Date;

pub const FILTER_KEYS: [&str; 5] = ["dte", "weekdays", "vix", "regimes", "excluded_dates"];
pub const MAX_DTE: i64 = 40;

pub fn filters(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Filters> {
    let fields = reader.object(json, path, &FILTER_KEYS, &[])?;
    let dte = optional_list(reader, &fields.at("dte"), fields.find("dte"), dte);
    let weekdays = optional_list(
        reader,
        &fields.at("weekdays"),
        fields.find("weekdays"),
        weekday,
    );
    let vix = match fields.find("vix") {
        None => {
            reader.error(Code::Type, &fields.at("vix"), "vix is required");
            None
        }
        Some(Json::Null) => Some(None),
        Some(value) => vix(reader, value, &fields.at("vix")).map(Some),
    };
    let dates = optional_list(
        reader,
        &fields.at("excluded_dates"),
        fields.find("excluded_dates"),
        date,
    );
    let regimes = match fields.find("regimes") {
        None | Some(Json::Null) => Some(None),
        Some(value) => regimes(reader, value, &fields.at("regimes")).map(Some),
    };
    Some(Filters {
        dte: dte?,
        weekdays: weekdays?,
        vix: vix?,
        regimes: regimes?,
        excluded_dates: dates?,
    })
}

fn regime_labels(
    reader: &mut Reader,
    json: &Json,
    path: &Pointer,
    known: &[&str],
) -> Option<Vec<String>> {
    let Json::Array(items) = json else {
        reader.error(Code::Filter, path, "a regime keeps a list of labels");
        return None;
    };
    let mut labels = Vec::with_capacity(items.len());
    for (index, item) in items.iter().enumerate() {
        match item {
            Json::String(label) if known.contains(&label.as_str()) => labels.push(label.clone()),
            _ => {
                let message = format!("a label here is one of {}", known.join(", "));
                reader.error(Code::Filter, &path.index(index), message.as_str());
                return None;
            }
        }
    }
    Some(labels)
}

fn regimes(
    reader: &mut Reader,
    json: &Json,
    path: &Pointer,
) -> Option<BTreeMap<String, Vec<String>>> {
    let Json::Object(entries) = json else {
        reader.error(Code::Filter, path, "regimes maps a regime to its labels");
        return None;
    };
    let mut kept = BTreeMap::new();
    for (regime, labels) in entries {
        let at = path.key(regime);
        let Some(known) = labels_of(regime) else {
            let message = "a regime is vix_bucket, realised_vol_tercile or trend";
            reader.error(Code::Filter, &at, message);
            return None;
        };
        kept.insert(regime.clone(), regime_labels(reader, labels, &at, known)?);
    }
    Some(kept)
}

fn optional_list<T>(
    reader: &mut Reader,
    path: &Pointer,
    found: Option<&Json>,
    read: fn(&mut Reader, &Json, &Pointer) -> Option<T>,
) -> Option<Option<Vec<T>>> {
    match found {
        None => {
            reader.error(
                Code::Type,
                path,
                "a filter is required: null when it is not used",
            );
            None
        }
        Some(Json::Null) => Some(None),
        Some(value) => {
            let items = reader.list(value, path)?;
            let read: Vec<Option<T>> = items
                .iter()
                .enumerate()
                .map(|(index, item)| read(reader, item, &path.index(index)))
                .collect();
            read.into_iter().collect::<Option<Vec<T>>>().map(Some)
        }
    }
}

fn dte(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<i16> {
    let in_range = match json {
        Json::Number(text) => text
            .parse::<i64>()
            .ok()
            .filter(|dte| (0..=MAX_DTE).contains(dte)),
        _ => None,
    };
    if in_range.is_none() {
        let found = match json {
            Json::Number(text) => text.clone(),
            other => other.kind().to_string(),
        };
        reader.error(
            Code::Dte,
            path,
            format!("{found} is not a DTE from 0 to {MAX_DTE}"),
        );
    }
    in_range.and_then(|dte| i16::try_from(dte).ok())
}

fn weekday(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<DayOfWeek> {
    let found = match json {
        Json::String(name) => DayOfWeek::from_name(name),
        _ => None,
    };
    if found.is_none() {
        reader.error(
            Code::Filter,
            path,
            "a weekday is one of mon, tue, wed, thu, fri, sat, sun",
        );
    }
    found
}

fn date(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<Date> {
    let found = match json {
        Json::String(text) => date_of(text),
        _ => None,
    };
    if found.is_none() {
        reader.error(
            Code::Filter,
            path,
            "a date is YYYY-MM-DD, and one that exists",
        );
    }
    found
}

fn vix(reader: &mut Reader, json: &Json, path: &Pointer) -> Option<VixFilter> {
    let fields = reader.object(json, path, &["op", "value_x100", "at", "origin"], &[])?;
    let pick = |reader: &mut Reader, key: &str, options: &[&str]| {
        let found = match fields.find(key) {
            Some(Json::String(text)) => options.iter().position(|option| option == text),
            _ => None,
        };
        if found.is_none() {
            let message = format!("{key} is one of {}", options.join(", "));
            reader.error(Code::Filter, &fields.at(key), message);
        }
        found
    };
    let op =
        pick(reader, "op", &["above", "below"]).map(|index| [VixOp::Above, VixOp::Below][index]);
    let at = pick(reader, "at", &["entry", "day_open"])
        .map(|index| [VixAt::Entry, VixAt::DayOpen][index]);
    let value = match fields.find("value_x100") {
        Some(Json::Number(text)) => text.parse::<i64>().ok().filter(|value| *value >= 0),
        _ => None,
    };
    if value.is_none() {
        let message = "value_x100 is India VIX × 100, a whole number of at least 0";
        reader.error(Code::Filter, &fields.at("value_x100"), message);
    }
    let origin = match fields.find("origin") {
        None | Some(Json::Null) => Some(None),
        Some(Json::String(name)) if name != INDIA_VIX && Underlying::from_name(name).is_some() => {
            Some(Some(name.clone()))
        }
        Some(_) => {
            let message = "origin is null (NIFTY's chain file) or another index's name";
            reader.error(Code::Filter, &fields.at("origin"), message);
            None
        }
    };
    Some(VixFilter {
        op: op?,
        value_x100: value?,
        at: at?,
        origin: origin?,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/read_filters.rs"]
mod tests;
