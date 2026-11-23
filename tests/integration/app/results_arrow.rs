use crate::app::Auth;
use crate::results::{Done, done_run, get, record_adjustment};
use crate::run_folder::write_view;
use crate::runs::RUNS;
use arrow::array::{Array, AsArray, RecordBatch};
use arrow::datatypes::Int64Type;
use arrow::ipc::reader::StreamReader;
use serde_json::Value;
use ssp_app::db::tables;
use ssp_app::http::arrow::ARROW_TYPE;
use ssp_core::results::settings::{DayOfWeek, Settings};
use std::collections::HashMap;
use std::io::Cursor;
use uuid::Uuid;

struct Stream {
    metadata: HashMap<String, String>,
    batch: RecordBatch,
}

async fn stream(done: &Done, auth: &Auth, route: &str) -> Stream {
    let path = format!("{RUNS}/{}/{route}", done.run);
    let (status, headers, bytes) = done.app.bytes(&path, auth).await;
    assert_eq!(status, 200, "{route}");
    assert_eq!(headers["content-type"], ARROW_TYPE);
    let reader = StreamReader::try_new(Cursor::new(bytes), None).unwrap();
    let schema = reader.schema();
    let metadata = schema.metadata().clone().into();
    let batches: Vec<RecordBatch> = reader.map(Result::unwrap).collect();
    let batch = arrow::compute::concat_batches(&schema, &batches).unwrap();
    Stream { metadata, batch }
}

impl Stream {
    fn texts(&self, name: &str) -> Vec<Option<String>> {
        let column = self.batch.column_by_name(name).unwrap().as_string::<i32>();
        (0..column.len())
            .map(|row| (!column.is_null(row)).then(|| column.value(row).to_string()))
            .collect()
    }

    fn wholes(&self, name: &str) -> Vec<Option<i64>> {
        let column = self
            .batch
            .column_by_name(name)
            .unwrap()
            .as_primitive::<Int64Type>();
        (0..column.len())
            .map(|row| (!column.is_null(row)).then(|| column.value(row)))
            .collect()
    }
}

fn from_json<T>(rows: &Value, name: &str, read: fn(&Value) -> Option<T>) -> Vec<Option<T>> {
    let rows = rows.as_array().unwrap();
    rows.iter().map(|row| read(&row[name])).collect()
}

fn texts(rows: &Value, name: &str) -> Vec<Option<String>> {
    from_json(rows, name, |cell| cell.as_str().map(str::to_string))
}

fn wholes(rows: &Value, name: &str) -> Vec<Option<i64>> {
    from_json(rows, name, Value::as_i64)
}

#[tokio::test]
async fn the_daily_stream_is_the_json_s_rows_under_the_json_s_names() {
    let done = done_run().await;
    let owner = &done.owner;
    let json = get(&done, owner, "daily").await;
    let days = &json.body["days"];
    let found = stream(&done, owner, "daily?format=arrow").await;
    assert_eq!(found.metadata["view"], json.body["view"].as_str().unwrap());
    assert_eq!(found.batch.num_rows(), days.as_array().unwrap().len());
    let mut keys: Vec<&str> = days[0]
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    let schema = found.batch.schema();
    let mut names: Vec<&str> = schema.fields().iter().map(|f| f.name().as_str()).collect();
    keys.sort_unstable();
    names.sort_unstable();
    assert_eq!(names, keys);
    assert_eq!(found.texts("date"), texts(days, "date"));
    assert_eq!(found.texts("weekday"), texts(days, "weekday"));
    assert_eq!(found.wholes("net_pnl_paise"), wholes(days, "net_pnl_paise"));
    assert_eq!(found.wholes("charges_paise"), wholes(days, "charges_paise"));
    done.app.stop().await;
}

#[tokio::test]
async fn a_day_filter_narrows_the_stream_as_it_narrows_the_json() {
    let done = done_run().await;
    let owner = &done.owner;
    let json = get(&done, owner, "daily?weekday=thu").await;
    let days = &json.body["days"];
    assert_eq!(days.as_array().unwrap().len(), 1);
    let found = stream(&done, owner, "daily?format=arrow&weekday=thu").await;
    assert_eq!(found.texts("date"), texts(days, "date"));
    done.app.stop().await;
}

#[tokio::test]
async fn the_equity_stream_says_its_resolution_and_a_date_narrows_it() {
    let done = done_run().await;
    let owner = &done.owner;
    let charges = tables::charges(&done.app.pool).await.unwrap();
    let unmoved = done.finished.view(&charges, &Settings::default());
    write_view(&done.folder, "base", &unmoved);
    let json = get(&done, owner, "equity?adjustment=base").await;
    let points = &json.body["points"];
    let found = stream(&done, owner, "equity?adjustment=base&format=arrow").await;
    assert_eq!(found.metadata["resolution"], "downsampled");
    assert_eq!(found.wholes("ts"), wholes(points, "ts"));
    assert_eq!(found.wholes("equity_paise"), wholes(points, "equity_paise"));
    let date = points[0]["date"].as_str().unwrap();
    let day = get(&done, owner, &format!("equity?adjustment=base&date={date}")).await;
    let route = format!("equity?adjustment=base&format=arrow&date={date}");
    let narrowed = stream(&done, owner, &route).await;
    assert_eq!(narrowed.wholes("ts"), wholes(&day.body["points"], "ts"));
    assert!(narrowed.batch.num_rows() < found.batch.num_rows());
    done.app.stop().await;
}

#[tokio::test]
async fn under_an_adjustment_the_stream_is_the_curve_at_day_resolution() {
    let done = done_run().await;
    let owner = &done.owner;
    let charges = tables::charges(&done.app.pool).await.unwrap();
    let settings = Settings {
        weekdays: Some(vec![DayOfWeek::Tue]),
        ..Settings::default()
    };
    let view = done.finished.view(&charges, &settings);
    let adjustment = Uuid::now_v7();
    write_view(&done.folder, &adjustment.to_string(), &view);
    let metrics = serde_json::to_value(&view.metrics).unwrap();
    record_adjustment(&done, adjustment, &settings, &metrics).await;
    let asked = format!("equity?adjustment={adjustment}");
    let json = get(&done, owner, &asked).await;
    assert_eq!(json.status, 200, "{}", json.text);
    let found = stream(&done, owner, &format!("{asked}&format=arrow")).await;
    assert_eq!(found.metadata["resolution"], "day");
    assert_eq!(found.metadata["view"], adjustment.to_string());
    assert_eq!(found.batch.num_columns(), 2);
    let points = &json.body["points"];
    assert_eq!(found.texts("date"), texts(points, "date"));
    assert_eq!(found.wholes("equity_paise"), wholes(points, "equity_paise"));
    done.app.stop().await;
}

#[tokio::test]
async fn another_format_is_refused_and_a_stranger_finds_nothing_in_either_format() {
    let done = done_run().await;
    let owner = &done.owner;
    for route in ["daily?format=parquet", "equity?format=csv"] {
        let reply = get(&done, owner, route).await;
        assert_eq!(reply.status, 400, "{route}: {}", reply.text);
        assert_eq!(reply.body["error"]["details"][0]["path"], "format");
    }
    let stranger = done.app.user(&done.admin, "eve").await;
    let reply = get(&done, &stranger, "daily?format=arrow").await;
    assert_eq!(reply.status, 404, "{}", reply.text);
    done.app.stop().await;
}
