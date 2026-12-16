use crate::adjustments::{apply, expected_on, finished};
use crate::runs::RUNS;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::db::tables;
use ssp_app::jobs::charged::charges_used;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::exchange::Exchange;
use ssp_core::instrument::InstrumentKey;
use ssp_core::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::json::read_json;
use ssp_core::results::settings::Settings;
use ssp_core::results::table::{read_table, write_table};
use ssp_core::results::trades::{TRADES_FILE, Trade};
use std::collections::BTreeSet;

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

#[tokio::test]
async fn an_adjustment_charges_a_bse_stock_future_on_bse_from_its_key() {
    let done = finished().await;
    let record: RunRecord = read_json(&done.folder.join(RUN_FILE)).unwrap();
    assert_eq!(record.exchange, "NSE");
    assert!(!done.folder.join("instruments.json").exists());
    let every = tables::charges(&done.app.pool).await.unwrap();
    let kept: Vec<_> = every
        .iter()
        .filter(|row| record.rows.charges.contains(&row.id) || row.exchange == Exchange::Bse)
        .cloned()
        .collect();
    let ids: BTreeSet<i64> = kept.iter().map(|row| row.id).collect();
    sqlx::query(
        "update jobs set progress = jsonb_set(progress, '{charge_rows}', $1) \
         where kind = 'builder_run' and target->>'run_id' = $2",
    )
    .bind(charges_used(&every, &ids).unwrap())
    .bind(done.run.to_string())
    .execute(&done.app.pool)
    .await
    .unwrap();
    let on_nse = expected_on(&done, &Settings::default(), Exchange::Nse, &kept);
    let future = InstrumentKey::parse("SFUT:BFO:INFY:2026-11-26").unwrap();
    let fills: Vec<Fill> = read_table(&done.folder.join(FILLS_FILE)).unwrap();
    let keyed: Vec<Fill> = fills
        .iter()
        .map(|fill| Fill {
            key: future,
            ..fill.clone()
        })
        .collect();
    write_table(&done.folder.join(FILLS_FILE), &keyed).unwrap();
    let on_bse = expected_on(&done, &Settings::default(), Exchange::Bse, &kept);
    assert_ne!(on_bse["charges"]["value"], on_nse["charges"]["value"]);
    let reply = apply(&done, &done.ann, json!({})).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    for name in ["charges", "net_pnl"] {
        assert_eq!(
            reply.body["metrics"][name]["value"], on_bse[name]["value"],
            "{name}"
        );
    }
}
