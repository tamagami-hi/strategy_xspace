use crate::archive::support::fixtures;
use crate::backtest::record::{ANALYSIS_DIR, BASE_VIEW, INSTRUMENTS_FILE};
use crate::registry::key::{Key, SecurityKind};
use crate::registry::table::Registry;
use crate::results::candles::CANDLE_FILLS_FILE;
use crate::results::daily::{DAILY_FILE, DailyRow};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::{SCHEMA_KEY, Table, days_date};
use crate::results::trades::{TRADES_FILE, Trade};
use crate::results::view::VIEW_DIR;
use arrow::array::{Array, AsArray, RecordBatch};
use arrow::datatypes::{
    DataType, Date32Type, Decimal128Type, Float64Type, Int8Type, Int16Type, Int32Type, Int64Type,
    Schema, UInt16Type, UInt32Type,
};
use parquet::arrow::arrow_reader::ParquetRecordBatchReaderBuilder;
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Arc;

const SWITCH: &str = "SSP_WRITE_GOLDENS";
const LOT_DISAGREEMENT: &str = "lot_disagreement";
const MEMBERS: [&str; 9] = [
    "fills",
    "trades",
    "days",
    "events",
    "view_days",
    "view_trades",
    "instruments",
    "candle_fills",
    "lot_disagreements",
];

pub(crate) struct Rows<'a> {
    pub(crate) fills: &'a [Fill],
    pub(crate) trades: &'a [Trade],
    pub(crate) events: &'a [Event],
    pub(crate) days: &'a [DailyRow],
}

pub(crate) fn key_text(key: &Key) -> String {
    let spelled = key.spelling();
    let kind = match key.kind() {
        SecurityKind::StockOption => "SOPT",
        SecurityKind::StockFuture => "SFUT",
        _ => return spelled,
    };
    let (_, rest) = spelled.split_once(':').unwrap();
    format!("{kind}:{rest}")
}

fn cell(column: &dyn Array, row: usize) -> Value {
    if column.is_null(row) {
        return Value::Null;
    }
    match column.data_type() {
        DataType::Boolean => Value::from(column.as_boolean().value(row)),
        DataType::Int8 => Value::from(column.as_primitive::<Int8Type>().value(row)),
        DataType::Int16 => Value::from(column.as_primitive::<Int16Type>().value(row)),
        DataType::Int32 => Value::from(column.as_primitive::<Int32Type>().value(row)),
        DataType::Int64 => Value::from(column.as_primitive::<Int64Type>().value(row)),
        DataType::UInt16 => Value::from(column.as_primitive::<UInt16Type>().value(row)),
        DataType::UInt32 => Value::from(column.as_primitive::<UInt32Type>().value(row)),
        DataType::Float64 => Value::from(column.as_primitive::<Float64Type>().value(row)),
        DataType::Utf8 => Value::from(column.as_string::<i32>().value(row)),
        DataType::Date32 => {
            let days = column.as_primitive::<Date32Type>().value(row);
            Value::from(days_date("date", days).unwrap().to_string())
        }
        DataType::Decimal128(..) => Value::from(
            column
                .as_primitive::<Decimal128Type>()
                .value(row)
                .to_string(),
        ),
        DataType::Dictionary(..) => {
            let dictionary = column.as_dictionary::<Int32Type>();
            let key = dictionary.keys().value(row) as usize;
            Value::from(dictionary.values().as_string::<i32>().value(key))
        }
        DataType::Map(..) => {
            let entries = column.as_map().value(row);
            let (names, values) = (
                entries.column(0).as_string::<i32>(),
                entries.column(1).as_string::<i32>(),
            );
            let object: Map<String, Value> = (0..entries.len())
                .map(|entry| (names.value(entry).to_string(), values.value(entry).into()))
                .collect();
            Value::Object(object)
        }
        other => panic!("a golden has no JSON form for {other}"),
    }
}

fn key_cell((table, at): (&str, usize), column: &dyn Array, row: usize, ids: &Registry) -> Value {
    if column.is_null(row) {
        return Value::Null;
    }
    let id = column.as_primitive::<UInt32Type>().value(row);
    let key = ids
        .key(id)
        .unwrap_or_else(|| panic!("{table} row {at} names security id {id}, unregistered"));
    Value::from(key_text(key))
}

fn rows_of(table: &str, batches: &[RecordBatch], ids: &Registry) -> Vec<Value> {
    let mut rows = Vec::new();
    for batch in batches {
        let schema = batch.schema();
        for row in 0..batch.num_rows() {
            let at = rows.len();
            let object: Map<String, Value> = schema
                .fields()
                .iter()
                .zip(batch.columns())
                .map(|(field, column)| match field.name().as_str() {
                    "security_id" => {
                        let key = key_cell((table, at), column.as_ref(), row, ids);
                        ("key".to_string(), key)
                    }
                    name => (name.to_string(), cell(column.as_ref(), row)),
                })
                .collect();
            rows.push(Value::Object(object));
        }
    }
    rows
}

fn batch_of<T: Table>(rows: &[T]) -> RecordBatch {
    let schema = Arc::new(Schema::new(T::fields()));
    RecordBatch::try_new(schema, T::columns(rows).unwrap()).unwrap()
}

fn batches_in(path: &Path) -> Vec<RecordBatch> {
    let file = File::open(path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let reader = ParquetRecordBatchReaderBuilder::try_new(file)
        .unwrap()
        .build()
        .unwrap();
    reader.map(Result::unwrap).collect()
}

fn named(rows: &[Value]) -> BTreeSet<String> {
    rows.iter()
        .filter_map(|row| row["key"].as_str())
        .map(str::to_string)
        .collect()
}

fn golden(
    (fills, trades, days): (Vec<Value>, Vec<Value>, Vec<Value>),
    events: Vec<Value>,
) -> Map<String, Value> {
    let (lots, events): (Vec<Value>, Vec<Value>) = events
        .into_iter()
        .partition(|event| event["kind"] == LOT_DISAGREEMENT);
    let mut instruments = named(&fills);
    instruments.extend(named(&events));
    let mut found = Map::new();
    found.insert("fills".into(), Value::Array(fills));
    found.insert("trades".into(), Value::Array(trades));
    found.insert("days".into(), Value::Array(days));
    found.insert("events".into(), Value::Array(events));
    found.insert("lot_disagreements".into(), Value::Array(lots));
    found.insert("instruments".into(), json!(instruments));
    found.insert("candle_fills".into(), Value::Null);
    found
}

fn carried(folder: &Path, ids: &Registry) -> Option<BTreeSet<String>> {
    let text = fs::read_to_string(folder.join(INSTRUMENTS_FILE)).ok()?;
    let read: Value = serde_json::from_str(&text).unwrap();
    let records = read["instruments"].as_array().unwrap();
    let keys = records.iter().map(|record| {
        let id = record["id"].as_u64().unwrap() as u32;
        let key = ids
            .key(id)
            .unwrap_or_else(|| panic!("{INSTRUMENTS_FILE} names security id {id}, unregistered"));
        key_text(key)
    });
    Some(keys.collect())
}

pub(crate) fn of_folder(folder: &Path, ids: &Registry) -> Value {
    let read = |table: &str, path: PathBuf| rows_of(table, &batches_in(&path), ids);
    let view = folder.join(ANALYSIS_DIR).join(BASE_VIEW).join(VIEW_DIR);
    let mut found = golden(
        (
            read("fills", folder.join(FILLS_FILE)),
            read("trades", folder.join(TRADES_FILE)),
            read("days", folder.join(DAILY_FILE)),
        ),
        read("events", folder.join(EVENTS_FILE)),
    );
    found.insert(
        "view_days".into(),
        Value::Array(read("view_days", view.join(DAILY_FILE))),
    );
    let view_trades = read("view_trades", view.join(TRADES_FILE));
    found.insert("view_trades".into(), Value::Array(view_trades));
    if let Ok(text) = fs::read_to_string(folder.join(CANDLE_FILLS_FILE)) {
        let mut candle_fills: Map<String, Value> = serde_json::from_str(&text).unwrap();
        candle_fills.remove(SCHEMA_KEY);
        found.insert("candle_fills".into(), Value::Object(candle_fills));
    }
    if let Some(carried) = carried(folder, ids) {
        let listed = found["instruments"].as_array().unwrap().iter();
        let mut named_here: BTreeSet<String> = listed
            .map(|key| key.as_str().unwrap().to_string())
            .collect();
        named_here.extend(named(found["lot_disagreements"].as_array().unwrap()));
        assert_eq!(carried, named_here, "{INSTRUMENTS_FILE}");
    }
    Value::Object(found)
}

pub(crate) fn of_rows(rows: Rows<'_>, ids: &Registry) -> Value {
    let read = |table: &str, batch: RecordBatch| rows_of(table, &[batch], ids);
    Value::Object(golden(
        (
            read("fills", batch_of(rows.fills)),
            read("trades", batch_of(rows.trades)),
            read("days", batch_of(rows.days)),
        ),
        read("events", batch_of(rows.events)),
    ))
}

fn path_of(name: &str) -> PathBuf {
    fixtures().join("goldens").join(format!("{name}.json"))
}

fn differ(name: &str, at: &str, kept: &Value, found: &Value) {
    match (kept, found) {
        (Value::Array(kept), Value::Array(found)) => {
            assert!(
                kept.len() == found.len(),
                "{name}: {at} has {} rows, its golden {}",
                found.len(),
                kept.len()
            );
            for (index, (kept, found)) in kept.iter().zip(found).enumerate() {
                differ(name, &format!("{at}[{index}]"), kept, found);
            }
        }
        (Value::Object(kept), Value::Object(found)) => {
            let names: BTreeSet<&String> = kept.keys().chain(found.keys()).collect();
            for column in names {
                let (old, new) = (&kept.get(column), &found.get(column));
                let (old, new) = (old.unwrap_or(&Value::Null), new.unwrap_or(&Value::Null));
                assert!(
                    kept.contains_key(column) == found.contains_key(column),
                    "{name}: {at}.{column} is in only one of the golden ({old}) and the run ({new})"
                );
                differ(name, &format!("{at}.{column}"), old, new);
            }
        }
        _ => assert!(
            kept == found,
            "{name}: {at} differs: the golden holds {kept}, the run {found}"
        ),
    }
}

pub(crate) fn check(name: &str, found: &Value) {
    let path = path_of(name);
    if std::env::var_os(SWITCH).is_some() {
        assert!(
            found.get("fills").is_some_and(Value::is_array),
            "{name} is no run's output; {SWITCH} records runs only"
        );
        let mut text = serde_json::to_string_pretty(found).unwrap();
        text.push('\n');
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        return;
    }
    let Ok(text) = fs::read_to_string(&path) else {
        panic!("no golden {name}; record it with {SWITCH}=1");
    };
    let kept: Map<String, Value> = serde_json::from_str(&text).unwrap();
    let found = found.as_object().unwrap();
    let mut members: Vec<&String> = kept.keys().chain(found.keys()).collect();
    let rank = |member: &str| MEMBERS.iter().position(|known| *known == member);
    members.sort_by_key(|member| (rank(member).unwrap_or(MEMBERS.len()), *member));
    members.dedup();
    for member in members {
        let (old, new) = (kept.get(member), found.get(member));
        let (Some(old), Some(new)) = (old, new) else {
            panic!("{name}: {member} is in only one of the golden and the run");
        };
        if member == "lot_disagreements" {
            if old != new {
                eprintln!("{LOT_DISAGREEMENT} differs in {name}:");
                eprintln!("golden: {}", serde_json::to_string_pretty(old).unwrap());
                eprintln!("run: {}", serde_json::to_string_pretty(new).unwrap());
            }
            continue;
        }
        differ(name, member, old, new);
    }
}

#[test]
#[should_panic(expected = "SSP_WRITE_GOLDENS")]
fn a_missing_golden_is_refused_naming_the_switch() {
    check("no_such_run", &json!({}));
}
