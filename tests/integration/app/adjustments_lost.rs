use crate::adjustments::{apply, finished};
use crate::runs::RUNS;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use ssp_core::results::table::{read_table, write_table};
use ssp_core::results::trades::{TRADES_FILE, Trade};

#[tokio::test]
async fn a_day_whose_exits_were_lost_is_left_out_of_an_adjustment_and_the_rest_is_known() {
    let done = finished().await;
    let days: Vec<DailyRow> = read_table(&done.folder.join(DAILY_FILE)).unwrap();
    let trades: Vec<Trade> = read_table(&done.folder.join(TRADES_FILE)).unwrap();
    let lost = days.last().unwrap().date;
    assert!(days.len() > 1 && days.iter().all(|day| day.status == DayStatus::Traded));
    let unpriced: Vec<Trade> = trades
        .iter()
        .map(|trade| match trade.entry_date == lost {
            true => Trade {
                exit_price: None,
                exit_ts: None,
                exit_fill_id: None,
                gross_pnl: None,
                net_pnl: None,
                ..trade.clone()
            },
            false => trade.clone(),
        })
        .collect();
    let unknown: Vec<DailyRow> = days
        .iter()
        .map(|day| match day.date == lost {
            true => DailyRow {
                gross_pnl: None,
                net_pnl: None,
                ..day.clone()
            },
            false => day.clone(),
        })
        .collect();
    write_table(&done.folder.join(TRADES_FILE), &unpriced).unwrap();
    write_table(&done.folder.join(DAILY_FILE), &unknown).unwrap();
    let reply = apply(&done, &done.ann, json!({})).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let kept: i64 = days.iter().filter_map(|day| day.net_pnl).sum::<i64>()
        - days.last().unwrap().net_pnl.unwrap();
    assert_eq!(reply.body["metrics"]["net_pnl"]["value"], json!(kept));
    let id = reply.body["adjustment_id"].as_str().unwrap();
    let path = format!("{RUNS}/{}/daily?adjustment={id}", done.run);
    let read = done.app.call(Method::GET, &path, &done.ann, None).await;
    let day = read.body["days"].as_array().unwrap().last().unwrap();
    assert_eq!(
        (&day["status"], &day["kept"], &day["net_pnl_paise"]),
        (&json!("no_data"), &json!(false), &Value::Null)
    );
    assert!(day["first_entry_ts"].is_i64());
}
