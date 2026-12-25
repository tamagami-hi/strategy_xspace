use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::support::files_in;
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::json::read_json;
use crate::results::table::read_table;
use crate::tables::{ChargeRow, InstrumentKind, LotSizeRow};
use serde_json::Value;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use time::Date;

pub const STAND_IN: &str = "Stand-in ";

pub fn lots_from(rows: &[LotSizeRow], name: &str, first_expiry: Date) -> Vec<LotSizeRow> {
    let mut kept: BTreeMap<InstrumentKind, LotSizeRow> = BTreeMap::new();
    for row in rows.iter().filter(|row| row.underlying == name) {
        let row = LotSizeRow {
            first_expiry,
            ..row.clone()
        };
        kept.insert(row.instrument_kind, row);
    }
    kept.into_values().collect()
}

pub fn charges_from(rows: &[ChargeRow], from: Date) -> Vec<ChargeRow> {
    let mut kept: BTreeMap<_, ChargeRow> = BTreeMap::new();
    for row in rows {
        let key = (
            row.exchange,
            row.instrument_kind,
            row.component,
            row.side,
            row.basis,
        );
        let row = ChargeRow {
            effective_from: from,
            ..row.clone()
        };
        kept.insert(key, row);
    }
    kept.into_values().collect()
}

pub fn fills(folder: &Path) -> Vec<Fill> {
    read_table(&folder.join(FILLS_FILE)).unwrap()
}

pub fn record(folder: &Path) -> RunRecord {
    read_json(&folder.join(RUN_FILE)).unwrap()
}

pub fn stood(labels: &[String]) -> Vec<&str> {
    let each = labels.iter().map(String::as_str);
    each.filter(|label| label.starts_with(STAND_IN)).collect()
}

fn unnamed(value: Value) -> Value {
    match value {
        Value::Object(members) => {
            let own = members.into_iter().filter(|(name, _)| name != "stand_ins");
            own.map(|(name, value)| (name, unnamed(value))).collect()
        }
        Value::Array(items) => {
            let said = |item: &Value| item.as_str().is_some_and(|text| text.starts_with(STAND_IN));
            let kept = items.into_iter().filter(|item| !said(item));
            kept.map(unnamed).collect()
        }
        other => other,
    }
}

pub fn same_but_for_the_naming(one: &Path, other: &Path) {
    assert_eq!(files_in(one), files_in(other));
    for file in files_in(one) {
        let [first, second] = [one, other].map(|folder| fs::read(folder.join(&file)).unwrap());
        match file.ends_with(".json") {
            true => {
                let read = |bytes: &[u8]| unnamed(serde_json::from_slice(bytes).unwrap());
                assert_eq!(read(&first), read(&second), "{file}");
            }
            false => assert!(first == second, "{file} differs"),
        }
    }
}
