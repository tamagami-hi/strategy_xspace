use crate::adjustments::{Finished, apply, finished};
use crate::runs::RUNS;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::backtest::input::LeftOut;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::metrics::report::METRICS_FILE;
use ssp_core::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use ssp_core::results::equity::{EQUITY_FILE, EquityPoint};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::json::{read_json, write_json};
use ssp_core::results::path::{PATH_FILE, Stretch};
use ssp_core::results::table::{read_table, write_table};
use std::collections::BTreeMap;
use std::fs;
use time::Date;

async fn read(done: &Finished, of: &str) -> Value {
    let path = format!("{RUNS}/{}/{of}adjustment=base", done.run);
    let reply = done.app.call(Method::GET, &path, &done.ann, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

fn sum(first: Option<i64>, second: Option<i64>) -> Option<i64> {
    first.zip(second).map(|(first, second)| first + second)
}

fn count_the_first_day_on_the_second(done: &Finished) -> (Date, Date) {
    let daily = done.folder.join(DAILY_FILE);
    let mut days: Vec<DailyRow> = read_table(&daily).unwrap();
    let first = days[0].clone();
    let (from, on) = (first.date, days[1].date);
    days[0] = first.clone().lost();
    let second = &mut days[1];
    second.trades += first.trades;
    second.gross_pnl = sum(second.gross_pnl, first.gross_pnl);
    second.spread_slippage = sum(second.spread_slippage, first.spread_slippage);
    second.charges = sum(second.charges, first.charges);
    second.net_pnl = sum(second.net_pnl, first.net_pnl);
    write_table(&daily, &days).unwrap();
    let (drawn, walked) = (done.folder.join(EQUITY_FILE), done.folder.join(PATH_FILE));
    let mut points: Vec<EquityPoint> = read_table(&drawn).unwrap();
    points.retain(|point| point.date != from);
    write_table(&drawn, &points).unwrap();
    let mut path: Vec<Stretch> = read_table(&walked).unwrap();
    path.retain(|stretch| stretch.date != from);
    write_table(&walked, &path).unwrap();
    let mut record: RunRecord = read_json(&done.folder.join(RUN_FILE)).unwrap();
    record.left_out.push(LeftOut {
        counted_on: Some(on),
        ..LeftOut::new(from, DayStatus::NoData, "counted later")
    });
    write_json(&done.folder.join(RUN_FILE), &record).unwrap();
    (from, on)
}

fn with_an_entry_never_seen_traded(done: &Finished) {
    let at = done.folder.join(FILLS_FILE);
    let mut fills: Vec<Fill> = read_table(&at).unwrap();
    fills[0].spread_slippage = None;
    write_table(&at, &fills).unwrap();
}

fn net_of(body: &Value) -> i64 {
    body["metrics"]["net_pnl"]["value"].as_i64().unwrap()
}

async fn as_the_base(done: &Finished, settings: Value) {
    let reply = apply(done, &done.ann, settings).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let analysis = done.folder.join("analysis");
    let own = analysis.join(reply.body["adjustment_id"].as_str().unwrap());
    for file in fs::read_dir(own.join("view")).unwrap() {
        let file = file.unwrap();
        let base = analysis.join("base/view").join(file.file_name());
        fs::copy(file.path(), base).unwrap();
    }
    let base = done.folder.join(METRICS_FILE);
    fs::copy(own.join("view").join(METRICS_FILE), base).unwrap();
}

fn drawn(curve: &Value) -> BTreeMap<i64, i64> {
    let points = curve["points"].as_array().unwrap().iter();
    let read = |point: &Value, of: &str| point[of].as_i64().unwrap();
    points
        .map(|point| (read(point, "ts"), read(point, "equity_paise")))
        .collect()
}

#[tokio::test]
async fn a_day_counted_on_the_next_keeps_its_fills_in_every_figure_of_the_view() {
    let done = finished().await;
    with_an_entry_never_seen_traded(&done);
    as_the_base(&done, json!({})).await;
    let (metrics, slippage) = (
        read(&done, "metrics?").await,
        read(&done, "slippage?").await,
    );
    let marked = drawn(&read(&done, "equity?most_points=all&").await);
    let (from, on) = count_the_first_day_on_the_second(&done);
    as_the_base(&done, json!({ "excluded_dates": ["2020-01-01"] })).await;
    let counted = read(&done, "metrics?").await;
    let rounding = net_of(&counted) - net_of(&metrics);
    assert!((0..=1).contains(&rounding), "{rounding}");
    let causes = &counted["unknown"]["causes"];
    assert_eq!(causes[0]["part"], "measured_slippage");
    assert_eq!(causes[0]["first_day"], json!(from.to_string()));
    assert_eq!(causes, &metrics["unknown"]["causes"]);
    assert_eq!(read(&done, "slippage?").await, slippage);
    let daily = read(&done, "daily?").await;
    let days = daily["days"].as_array().unwrap();
    let day = |date: Date| -> &Value {
        let date = json!(date.to_string());
        days.iter().find(|day| day["date"] == date).unwrap()
    };
    assert_eq!(day(from)["status"], "no_data");
    assert_eq!(day(from)["unknown"], json!([]));
    assert_eq!(day(on)["left_out"], Value::Null);
    assert_eq!(day(on)["unknown"], json!(["measured_slippage"]));
    let curve = drawn(&read(&done, "equity?most_points=all&").await);
    assert!(curve.len() > 2 && curve.len() < marked.len());
    assert_eq!(curve.values().last(), Some(&net_of(&counted)));
    for (ts, equity) in curve {
        let apart = equity - marked[&ts];
        assert!((-1..=1).contains(&apart), "{ts}: {apart}");
    }
}

#[tokio::test]
async fn a_fill_of_a_day_counted_on_the_next_names_that_day_and_no_other_fill_does() {
    let done = finished().await;
    let named = |fills: &Value| -> Vec<(String, Option<String>)> {
        let text = |fill: &Value, of: &str| fill[of].as_str().map(str::to_string);
        let rows = fills["items"].as_array().unwrap().iter();
        rows.map(|fill| (text(fill, "date").unwrap(), text(fill, "counted_on")))
            .collect()
    };
    let before = named(&read(&done, "fills?limit=500&").await);
    assert!(before.iter().all(|(_, counted)| counted.is_none()));
    let (from, on) = count_the_first_day_on_the_second(&done);
    let after = named(&read(&done, "fills?limit=500&").await);
    let (from, on) = (from.to_string(), on.to_string());
    let counted = |date: &String| (*date == from).then(|| on.clone());
    let wanted: Vec<(String, Option<String>)> = before
        .iter()
        .map(|(date, _)| (date.clone(), counted(date)))
        .collect();
    assert!(wanted.iter().any(|(_, counted)| counted.is_some()));
    assert!(wanted.iter().any(|(_, counted)| counted.is_none()));
    assert_eq!(after, wanted);
}
