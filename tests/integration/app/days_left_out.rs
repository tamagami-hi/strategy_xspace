use crate::adjustments::finished;
use crate::runs::RUNS;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::backtest::input::LeftOut;
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW, RUN_FILE, RunRecord};
use ssp_core::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use ssp_core::results::json::{read_json, write_json};
use ssp_core::results::table::{read_table, write_table};
use ssp_core::results::view::{VIEW_DIR, ViewDay};

const DETAIL: &str = "the registry has no id for OPT:NFO:NIFTY:2026-10-28:2420000:CE";

#[tokio::test]
async fn an_unregistered_day_reads_as_unregistered_and_its_stored_row_stays_no_data() {
    let done = finished().await;
    let base = done
        .folder
        .join(ANALYSIS_DIR)
        .join(BASE_VIEW)
        .join(VIEW_DIR)
        .join(DAILY_FILE);
    let viewed: Vec<ViewDay> = read_table(&base).unwrap();
    let days: Vec<DailyRow> = read_table(&done.folder.join(DAILY_FILE)).unwrap();
    let last = days.last().unwrap().clone();
    let left = DailyRow::left_out(last.date, DayStatus::NoData, last.dte_nearest);
    let rows: Vec<DailyRow> = days
        .iter()
        .map(|day| match day.date == last.date {
            true => left.clone(),
            false => day.clone(),
        })
        .collect();
    let views: Vec<ViewDay> = viewed
        .iter()
        .map(|viewed| match viewed.day.date == last.date {
            true => ViewDay {
                day: left.clone(),
                ..viewed.clone()
            },
            false => viewed.clone(),
        })
        .collect();
    write_table(&done.folder.join(DAILY_FILE), &rows).unwrap();
    write_table(&base, &views).unwrap();
    let mut record: RunRecord = read_json(&done.folder.join(RUN_FILE)).unwrap();
    record
        .left_out
        .push(LeftOut::unregistered(last.date, DETAIL.to_string()));
    write_json(&done.folder.join(RUN_FILE), &record).unwrap();
    let path = format!("{RUNS}/{}/daily", done.run);
    let read = done.app.call(Method::GET, &path, &done.ann, None).await;
    assert_eq!(read.status, 200, "{}", read.text);
    let served = read.body["days"].as_array().unwrap();
    let named = served.last().unwrap();
    assert_eq!(named["status"], json!("no_data"));
    assert_eq!(
        named["left_out"],
        json!({ "status": "unregistered", "detail": DETAIL })
    );
    assert!(
        served[..served.len() - 1]
            .iter()
            .all(|day| day["left_out"] == Value::Null)
    );
    let stored: Vec<DailyRow> = read_table(&done.folder.join(DAILY_FILE)).unwrap();
    assert_eq!(stored, rows);
    assert_eq!(stored.last().unwrap().status, DayStatus::NoData);
}
