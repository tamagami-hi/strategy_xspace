use crate::{worker_attribution, worker_margin, worker_rows};
use arrow::array::{Array, AsArray, RecordBatch};
use arrow::datatypes::{
    DataType, Date32Type, Decimal128Type, Float64Type, Int8Type, Int16Type, Int32Type, Int64Type,
    Schema, UInt16Type, UInt32Type,
};
use serde_json::{Map, Value};
use ssp_core::metrics::joint::RunFiles;
use ssp_core::metrics::positions::{Books, positions};
use ssp_core::results::SSP_SCHEMA;
use ssp_core::results::json::write_json;
use ssp_core::results::positions::Position;
use ssp_core::results::table::{Table, days_date, write_table};
use ssp_core::validation::cpcv::path_sharpes;
use ssp_core::validation::cscv::cscv;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const REWRITE: &str = "SSP_WRITE_WORKER_FIXTURES";
const VALUES: &str = "values.json";
const VIEW: &str = "run/analysis/base/view";
const ATTRIBUTED: &str = "run/analysis/base-attribution/view";
const MARGINED: &str = "run/analysis/base-margin/view";
const SWEEP_VIEW: &str = "sweep/analysis/base/view";
const GROUPS: usize = 4;

fn committed() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/python/fixtures/results")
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
            let (kinds, labels) = (
                entries.column(0).as_string::<i32>(),
                entries.column(1).as_string::<i32>(),
            );
            let object: Map<String, Value> = (0..entries.len())
                .map(|entry| (kinds.value(entry).to_string(), labels.value(entry).into()))
                .collect();
            Value::Object(object)
        }
        other => panic!("the worker's fixtures have no JSON form for {other}"),
    }
}

fn rows_of<T: Table>(rows: &[T]) -> Value {
    let schema = Arc::new(Schema::new(T::fields()));
    let batch = RecordBatch::try_new(schema.clone(), T::columns(rows).unwrap()).unwrap();
    let rows = (0..batch.num_rows())
        .map(|row| {
            let object: Map<String, Value> = schema
                .fields()
                .iter()
                .zip(batch.columns())
                .map(|(field, column)| (field.name().clone(), cell(column.as_ref(), row)))
                .collect();
            Value::Object(object)
        })
        .collect();
    Value::Array(rows)
}

fn table<T: Table>(root: &Path, values: &mut Map<String, Value>, name: &str, rows: &[T]) {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    write_table(&path, rows).unwrap();
    values.insert(name.to_string(), rows_of(rows));
}

fn trials() -> Vec<Vec<f64>> {
    vec![
        vec![120.0, -40.0, 75.0, 30.0, -60.0, 95.0, 15.0, -20.0],
        vec![-35.0, 80.0, 20.0, -55.0, 110.0, 5.0, -15.0, 60.0],
        vec![45.0, 25.0, -70.0, 90.0, 10.0, -30.0, 65.0, 35.0],
    ]
}

fn write_attribution_view(root: &Path, values: &mut Map<String, Value>) {
    let view = Path::new(ATTRIBUTED);
    table(
        root,
        values,
        &format!("{ATTRIBUTED}/attribution.parquet"),
        &worker_attribution::days(),
    );
    table(
        root,
        values,
        &format!("{ATTRIBUTED}/book.parquet"),
        &worker_attribution::book(),
    );
    table(
        root,
        values,
        &format!("{ATTRIBUTED}/held_on.parquet"),
        &worker_attribution::held_on(),
    );
    let folder = root.join(view);
    write_json(
        &folder.join("attribution.json"),
        &worker_attribution::record(),
    )
    .unwrap();
    copy_view(&folder);
}

fn view_positions() -> Vec<Position> {
    let (fills, kept) = (worker_rows::fills(), worker_rows::run_trades());
    let files = RunFiles {
        fills: &fills,
        trades: &kept,
        path: &[],
        intraday: true,
    };
    positions(&worker_rows::view_trades(), &Books::one(), &files).rows
}

fn copy_view(folder: &Path) {
    write_json(&folder.join("view.json"), &worker_rows::view_record()).unwrap();
    write_table(&folder.join("daily.parquet"), &worker_rows::view_days()).unwrap();
    write_table(&folder.join("trades.parquet"), &worker_rows::view_trades()).unwrap();
}

fn write_margin_view(root: &Path, values: &mut Map<String, Value>) {
    let rows = format!("{MARGINED}/margin.parquet");
    table(root, values, &rows, &worker_margin::days());
    let folder = root.join(MARGINED);
    write_json(&folder.join("margin.json"), &worker_margin::record()).unwrap();
    copy_view(&folder);
}

fn write_fixtures(root: &Path) {
    let mut values = Map::new();
    table(
        root,
        &mut values,
        "run/fills.parquet",
        &worker_rows::fills(),
    );
    table(
        root,
        &mut values,
        "run/trades.parquet",
        &worker_rows::run_trades(),
    );
    table(
        root,
        &mut values,
        "run/daily.parquet",
        &worker_rows::run_days(),
    );
    table(
        root,
        &mut values,
        "run/equity.parquet",
        &worker_rows::equity(),
    );
    table(
        root,
        &mut values,
        "run/entry_iv.parquet",
        &worker_rows::entry_ivs(),
    );
    table(
        root,
        &mut values,
        "run/events.parquet",
        &worker_rows::events(),
    );
    let view = format!("{VIEW}/daily.parquet");
    table(root, &mut values, &view, &worker_rows::view_days());
    let trades = format!("{VIEW}/trades.parquet");
    table(root, &mut values, &trades, &worker_rows::view_trades());
    let positions = format!("{VIEW}/positions.parquet");
    table(root, &mut values, &positions, &view_positions());
    let market = "market/daily/NIFTY.parquet";
    table(root, &mut values, market, &worker_rows::market());
    let series = trials();
    let found = cscv(&series, GROUPS).unwrap();
    let cscv_table = format!("{SWEEP_VIEW}/cscv.parquet");
    table(root, &mut values, &cscv_table, &found.selections);
    let cpcv_table = format!("{SWEEP_VIEW}/cpcv.parquet");
    let paths = path_sharpes(&series, &found).unwrap();
    table(root, &mut values, &cpcv_table, &paths);
    let record = worker_rows::view_record();
    write_json(&root.join(VIEW).join("view.json"), &record).unwrap();
    let mut written = serde_json::to_value(&record).unwrap();
    written["ssp_schema"] = Value::from(SSP_SCHEMA);
    values.insert(format!("{VIEW}/view.json"), written);
    write_attribution_view(root, &mut values);
    write_margin_view(root, &mut values);
    let mut bytes = serde_json::to_vec_pretty(&Value::Object(values)).unwrap();
    bytes.push(b'\n');
    fs::write(root.join(VALUES), bytes).unwrap();
}

fn files_under(root: &Path, folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_under(root, &path, found);
        } else {
            found.push(path.strip_prefix(root).unwrap().to_path_buf());
        }
    }
}

#[test]
fn the_worker_s_fixtures_are_the_bytes_ssp_core_writes_today() {
    let fresh = tempfile::tempdir().unwrap();
    write_fixtures(fresh.path());
    let mut files = Vec::new();
    files_under(fresh.path(), fresh.path(), &mut files);
    files.sort();
    assert_eq!(files.len(), 26, "{files:?}");
    if std::env::var_os(REWRITE).is_some() {
        for file in &files {
            let target = committed().join(file);
            fs::create_dir_all(target.parent().unwrap()).unwrap();
            fs::copy(fresh.path().join(file), target).unwrap();
        }
    }
    for file in &files {
        let now = fs::read(fresh.path().join(file)).unwrap();
        let kept = fs::read(committed().join(file)).unwrap_or_default();
        assert!(
            now == kept,
            "tests/python/fixtures/results/{} is not what ssp-core writes today; \
             write them again with {REWRITE}=1 cargo test --test app worker_files",
            file.display()
        );
    }
}
