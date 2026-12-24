use crate::adjustments::{apply, expected_on, finished};
use crate::runs::RUNS;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::db::tables;
use ssp_app::jobs::charged::charges_used;
use ssp_core::backtest::left_out::LeftOutCycle;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::exchange::Exchange;
use ssp_core::instrument::InstrumentKey;
use ssp_core::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use ssp_core::results::events::{EVENTS_FILE, Event};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::json::{read_json, write_json};
use ssp_core::results::settings::Settings;
use ssp_core::results::table::{read_table, write_table};
use ssp_core::results::trades::{TRADES_FILE, Trade};
use ssp_core::results::view::ViewDay;
use std::collections::BTreeSet;
use time::Date;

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
async fn a_cycle_the_run_left_out_is_named_its_trades_shown_and_none_of_it_counted() {
    let done = finished().await;
    let days: Vec<DailyRow> = read_table(&done.folder.join(DAILY_FILE)).unwrap();
    let trades: Vec<Trade> = read_table(&done.folder.join(TRADES_FILE)).unwrap();
    let last = days.last().unwrap();
    let gone: Vec<&Trade> = trades
        .iter()
        .filter(|trade| trade.entry_date == last.date)
        .collect();
    let ids: Vec<u32> = gone.iter().map(|trade| trade.trade_id).collect();
    assert!(!ids.is_empty() && ids.len() < trades.len());
    let mut rows = days.clone();
    rows.last_mut().unwrap().clone_from(&last.clone().lost());
    write_table(&done.folder.join(DAILY_FILE), &rows).unwrap();
    let mut record: RunRecord = read_json(&done.folder.join(RUN_FILE)).unwrap();
    record.left_out_cycles = Some(vec![LeftOutCycle {
        entered: last.date,
        from_ts: gone[0].entry_ts,
        until_ts: gone[0].entry_ts + 86_400_000,
        legs: vec!["ce_short".to_string()],
        trades: ids.clone(),
        last_mark_paise: Some(-1_234),
        last_mark_ts: Some(gone[0].entry_ts),
        reason: None,
    }]);
    write_json(&done.folder.join(RUN_FILE), &record).unwrap();
    let reply = apply(&done, &done.ann, json!({})).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let kept: i64 = days.iter().filter_map(|day| day.net_pnl).sum::<i64>() - last.net_pnl.unwrap();
    assert_eq!(reply.body["metrics"]["net_pnl"]["value"], json!(kept));
    let labels = reply.body["metrics"]["labels"].as_array().unwrap();
    let said = labels.iter().filter_map(Value::as_str);
    let said: Vec<&str> = said.filter(|label| label.contains("left out")).collect();
    assert_eq!(said, ["1 position left out: an exit had no price"]);
    let id = reply.body["adjustment_id"].as_str().unwrap();
    let read = async |of: &str| {
        let path = format!("{RUNS}/{}/{of}?adjustment={id}", done.run);
        done.app
            .call(Method::GET, &path, &done.ann, None)
            .await
            .body
    };
    let named = &read("daily").await["left_out_cycles"][0];
    assert_eq!(named["entered"], json!(last.date.to_string()));
    assert_eq!(named["last_mark_paise"], -1_234);
    let page = read("trades").await;
    let shown = |rows: &Value| -> Vec<u64> {
        let rows = rows.as_array().unwrap().iter();
        rows.map(|row| row["trade_id"].as_u64().unwrap()).collect()
    };
    let wanted: Vec<u64> = ids.iter().map(|id| u64::from(*id)).collect();
    assert_eq!(shown(&page["left_out"]), wanted);
    assert!(shown(&page["items"]).iter().all(|id| !wanted.contains(id)));
    let ends: BTreeSet<u64> = gone
        .iter()
        .flat_map(|trade| [Some(trade.entry_fill_id), trade.exit_fill_id])
        .flatten()
        .map(u64::from)
        .collect();
    let fills = read("fills").await;
    let marked: BTreeSet<u64> = fills["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|fill| fill["left_out"] == json!(true))
        .map(|fill| fill["fill_id"].as_u64().unwrap())
        .collect();
    assert_eq!(marked, ends);
}

#[tokio::test]
async fn a_left_out_cycle_s_events_are_no_cause_of_a_kept_day_s_unknown() {
    let done = finished().await;
    let view = done.folder.join("analysis/base/view").join(DAILY_FILE);
    let mut days: Vec<ViewDay> = read_table(&view).unwrap();
    let (lost, unknown) = (days[0].day.date, days[1].day.date);
    let entered = days[0].day.first_entry_ts.unwrap();
    days[0].day = days[0].day.clone().lost();
    days[0].kept = false;
    (days[1].day.gross_pnl, days[1].day.net_pnl) = (None, None);
    write_table(&view, &days).unwrap();
    let logged = done.folder.join(EVENTS_FILE);
    let mut events: Vec<Event> = read_table(&logged).unwrap();
    let said = |ts: i64, date: Date, kind: &str, detail: Value| Event {
        ts,
        date,
        kind: kind.to_string(),
        leg: None,
        key: None,
        detail: detail.to_string(),
    };
    let later = days[1].day.first_entry_ts.unwrap();
    events.push(said(
        entered + 1_000,
        lost,
        "unfilled_at_close",
        json!({ "valued": false }),
    ));
    events.push(said(
        later,
        unknown,
        "holding_mark",
        json!({ "unknown": "no_session_price" }),
    ));
    write_table(&logged, &events).unwrap();
    let causes = async || {
        let path = format!("{RUNS}/{}/metrics", done.run);
        let read = done.app.call(Method::GET, &path, &done.ann, None).await;
        assert_eq!(read.status, 200, "{}", read.text);
        let causes = read.body["unknown"]["causes"].as_array().unwrap().clone();
        let gross = causes.iter().find(|cause| cause["part"] == "gross_pnl");
        gross.unwrap()["engine"].clone()
    };
    assert_eq!(
        causes().await,
        json!(["no_session_price", "unfilled_at_close"])
    );
    let mut record: RunRecord = read_json(&done.folder.join(RUN_FILE)).unwrap();
    record.left_out_cycles = Some(vec![LeftOutCycle {
        entered: lost,
        from_ts: entered,
        until_ts: entered + 60_000,
        legs: vec!["ce_short".to_string()],
        trades: Vec::new(),
        last_mark_paise: None,
        last_mark_ts: None,
        reason: None,
    }]);
    write_json(&done.folder.join(RUN_FILE), &record).unwrap();
    assert_eq!(causes().await, json!(["no_session_price"]));
    let path = format!("{RUNS}/{}/events?date={lost}", done.run);
    let read = done.app.call(Method::GET, &path, &done.ann, None).await;
    assert!(read.text.contains("unfilled_at_close"), "{}", read.text);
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
