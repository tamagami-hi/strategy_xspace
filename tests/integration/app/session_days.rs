use crate::adjustments::finished;
use crate::runs::RUNS;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::backtest::record::{GapDay, HeldDay, RUN_FILE, RunRecord};
use ssp_core::results::daily::{DAILY_FILE, DailyRow};
use ssp_core::results::fills::{ChargeComponents, FILLS_FILE, Fill};
use ssp_core::results::json::{read_json, write_json};
use ssp_core::results::table::{read_table, write_table};
use ssp_core::results::trades::{TRADES_FILE, Trade};
use std::collections::BTreeMap;

fn dtes(rows: &Value, key: &str) -> Vec<Value> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| row[key].clone())
        .collect()
}

#[tokio::test]
async fn a_session_run_s_days_and_trades_read_their_session_counts() {
    let done = finished().await;
    let days: Vec<DailyRow> = read_table(&done.folder.join(DAILY_FILE)).unwrap();
    let trades: Vec<Trade> = read_table(&done.folder.join(TRADES_FILE)).unwrap();
    let daily = format!("{RUNS}/{}/daily", done.run);
    let listed = format!("{RUNS}/{}/trades", done.run);
    let calendar = done.app.call(Method::GET, &daily, &done.ann, None).await;
    assert_eq!(calendar.body["dte_basis"], json!("calendar"));
    let stored: Vec<Value> = days.iter().map(|day| json!(day.dte_nearest)).collect();
    assert_eq!(dtes(&calendar.body["days"], "dte_nearest"), stored);
    let mut record: RunRecord = read_json(&done.folder.join(RUN_FILE)).unwrap();
    let counted: BTreeMap<_, _> = days
        .iter()
        .enumerate()
        .map(|(place, day)| (day.date, Some(20 + place as i16)))
        .collect();
    record.session_dte = Some(counted);
    let first = trades[0].trade_id;
    record.trade_session_dte = Some(BTreeMap::from([(first, Some(30))]));
    write_json(&done.folder.join(RUN_FILE), &record).unwrap();
    let session = done.app.call(Method::GET, &daily, &done.ann, None).await;
    assert_eq!(session.status, 200, "{}", session.text);
    assert_eq!(session.body["dte_basis"], json!("session"));
    let shown: Vec<Value> = (0..days.len()).map(|place| json!(20 + place)).collect();
    assert_eq!(dtes(&session.body["days"], "dte_nearest"), shown);
    let only = done
        .app
        .call(Method::GET, &format!("{daily}?dte=21"), &done.ann, None)
        .await;
    assert_eq!(dtes(&only.body["days"], "dte_nearest"), [json!(21)]);
    let read = done.app.call(Method::GET, &listed, &done.ann, None).await;
    assert_eq!(read.body["dte_basis"], json!("session"));
    let items = read.body["items"].as_array().unwrap();
    let by_id = |id: u32| items.iter().find(|item| item["trade_id"] == json!(id));
    assert_eq!(by_id(first).unwrap()["dte"], json!(30));
    if let Some(other) = trades.get(1) {
        assert_eq!(by_id(other.trade_id).unwrap()["dte"], Value::Null);
    }
    let thirty = format!("{listed}?dte=30");
    let kept = done.app.call(Method::GET, &thirty, &done.ann, None).await;
    assert_eq!(dtes(&kept.body["items"], "trade_id"), [json!(first)]);
    let by = format!("{RUNS}/{}/breakdown?by=dte", done.run);
    let grouped = done.app.call(Method::GET, &by, &done.ann, None).await;
    assert_eq!(grouped.status, 200, "{}", grouped.text);
    assert_eq!(grouped.body["dte_basis"], json!("session"));
    assert_eq!(grouped.body["rows"][0]["key"], json!("30"));
}

#[tokio::test]
async fn the_days_name_each_day_a_crossing_bridged_a_gap_with_its_longest() {
    let done = finished().await;
    let days: Vec<DailyRow> = read_table(&done.folder.join(DAILY_FILE)).unwrap();
    let daily = format!("{RUNS}/{}/daily", done.run);
    let mut record: RunRecord = read_json(&done.folder.join(RUN_FILE)).unwrap();
    record.crosses_after_gaps = None;
    write_json(&done.folder.join(RUN_FILE), &record).unwrap();
    let before = done.app.call(Method::GET, &daily, &done.ann, None).await;
    assert_eq!(before.body["crosses_after_gaps"], Value::Null);
    record.crosses_after_gaps = Some(vec![GapDay {
        date: days[0].date,
        longest_gap_seconds: 252,
    }]);
    write_json(&done.folder.join(RUN_FILE), &record).unwrap();
    let after = done.app.call(Method::GET, &daily, &done.ann, None).await;
    assert_eq!(
        after.body["crosses_after_gaps"],
        json!([{"date": days[0].date.to_string(), "longest_gap_seconds": 252}])
    );
}

#[tokio::test]
async fn a_day_with_an_exit_at_its_contract_s_last_trade_counts_such_exits_in_its_row() {
    let done = finished().await;
    let daily = format!("{RUNS}/{}/daily", done.run);
    let path = done.folder.join(FILLS_FILE);
    let mut fills: Vec<Fill> = read_table(&path).unwrap();
    let last = fills.iter_mut().rfind(|fill| !fill.opens).unwrap();
    let date = last.date.to_string();
    last.unfilled_at_close = true;
    let charges = last.charges;
    let mut counts = Vec::new();
    for charges in [charges, ChargeComponents::default()] {
        fills.iter_mut().rfind(|fill| !fill.opens).unwrap().charges = charges;
        write_table(&path, &fills).unwrap();
        let read = done.app.call(Method::GET, &daily, &done.ann, None).await;
        let days = read.body["days"].as_array().unwrap();
        let on = |own: bool| {
            let own = days
                .iter()
                .filter(|day| (day["date"] == json!(date)) == own);
            own.map(|day| day.get("last_trades").cloned())
                .collect::<Vec<_>>()
        };
        assert!(on(false).iter().all(Option::is_none));
        counts.push(on(true));
    }
    assert_eq!(counts, [vec![Some(json!(1))], vec![None]]);
}

#[tokio::test]
async fn the_days_name_each_day_a_decision_waited_on_a_frame_over_5_s_old() {
    let done = finished().await;
    let days: Vec<DailyRow> = read_table(&done.folder.join(DAILY_FILE)).unwrap();
    let daily = format!("{RUNS}/{}/daily", done.run);
    let mut record: RunRecord = read_json(&done.folder.join(RUN_FILE)).unwrap();
    record.held_decisions = None;
    write_json(&done.folder.join(RUN_FILE), &record).unwrap();
    let before = done.app.call(Method::GET, &daily, &done.ann, None).await;
    assert_eq!(before.body["held_decisions"], Value::Null);
    record.held_decisions = Some(vec![HeldDay {
        date: days[0].date,
        held: 7,
    }]);
    write_json(&done.folder.join(RUN_FILE), &record).unwrap();
    let after = done.app.call(Method::GET, &daily, &done.ann, None).await;
    assert_eq!(
        after.body["held_decisions"],
        json!([{"date": days[0].date.to_string(), "held": 7}])
    );
}
