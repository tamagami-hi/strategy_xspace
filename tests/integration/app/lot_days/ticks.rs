use super::*;
use crate::lot_refresh::audited;
use serde_json::{Value, json};

const DECEMBER_14: &str = include_str!("../../../fixtures/lot_days/NSE_FO_contract_14122026.csv");

type Tick = (String, String, i64, Date, String);

async fn ticks(app: &TestApp) -> Vec<Tick> {
    sqlx::query_as(
        "select underlying, instrument_kind, tick_paise, effective_from, source \
         from tick_sizes order by 1, 2, 4",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn ticks_until(app: &TestApp, count: usize) -> Vec<Tick> {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    loop {
        let found = ticks(app).await;
        if found.len() == count {
            return found;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{} tick rows, not {count}: {found:?}",
            found.len()
        );
        looked_again(app).await;
    }
}

fn imported(underlying: &str, kind: &str, tick: i64, day: Date) -> Tick {
    let (date, month, year) = (day.day(), u8::from(day.month()), day.year());
    let source = format!("nse NSE_FO_contract_{date:02}{month:02}{year}.csv.gz {day}");
    (underlying.to_string(), kind.to_string(), tick, day, source)
}

fn december_14(day: Date) -> Vec<Tick> {
    [
        ("BANKNIFTY", "index_future", 20),
        ("BANKNIFTY", "index_option", 5),
        ("FINNIFTY", "index_option", 5),
        ("INFY", "stock_option", 1),
        ("MIDCPNIFTY", "index_option", 5),
        ("NIFTY", "index_future", 10),
        ("NIFTY", "index_option", 5),
        ("RELIANCE", "stock_option", 5),
    ]
    .into_iter()
    .map(|(underlying, kind, tick)| imported(underlying, kind, tick, day))
    .collect()
}

fn unknown() -> Value {
    json!([
        { "underlying": "INFY", "instrument_kind": "stock_future" },
        { "underlying": "RELIANCE", "instrument_kind": "stock_future" },
    ])
}

#[tokio::test]
async fn each_day_s_file_enters_a_tick_where_it_changes_and_disagreeing_contracts_add_none() {
    let (span, first) = (TempDir::new().unwrap(), date!(2026 - 12 - 14));
    store_day(span.path(), "2026-12-14", Some(&gzipped(DECEMBER_14)));
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    scans_seen(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    assert_eq!(ticks_until(&app, 8).await, december_14(first));
    let note: String = sqlx::query_scalar("select distinct note from tick_sizes")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(note.starts_with("BidIntrvl"), "{note}");
    let read = audited(&app, "nse_lots_read").await;
    assert_eq!(
        read[0]["ticks"],
        json!({ "added": 8, "unknown": unknown() })
    );
    store_day(span.path(), "2026-12-15", Some(&gzipped(DECEMBER_14)));
    let lines: Vec<String> = DECEMBER_14
        .lines()
        .map(|line| match line.starts_with("60003,") {
            true => line.replacen(",65,65,10,", ",65,65,5,", 1),
            false => line.to_string(),
        })
        .collect();
    let changed = format!("{}\n", lines.join("\n"));
    assert_ne!(changed, DECEMBER_14);
    store_day(span.path(), "2026-12-16", Some(&gzipped(&changed)));
    looked_again(&app).await;
    files_read(&app, "nse", 3).await;
    let mut expected = december_14(first);
    expected.push(imported("NIFTY", "index_future", 5, date!(2026 - 12 - 16)));
    expected.sort_by(|one, other| (&one.0, &one.1, one.3).cmp(&(&other.0, &other.1, other.3)));
    assert_eq!(ticks_until(&app, 9).await, expected);
    let read = audited(&app, "nse_lots_read").await;
    assert_eq!(read[1]["ticks"]["added"], 0, "{read:?}");
    assert_eq!(read[2]["ticks"]["added"], 1, "{read:?}");
    let rows = ssp_app::db::tick_sizes::tick_rows(&app.pool).await.unwrap();
    let nifty: Vec<_> = rows
        .iter()
        .filter(|row| {
            row.underlying == "NIFTY" && row.instrument_kind == InstrumentKind::IndexFuture
        })
        .map(|row| (row.tick_paise, row.effective_from))
        .collect();
    assert_eq!(nifty, [(10, first), (5, date!(2026 - 12 - 16))]);
    app.stop().await;
}

#[tokio::test]
async fn days_read_before_ticks_were_imported_are_read_once_more_for_them() {
    let (span, first) = (TempDir::new().unwrap(), date!(2026 - 12 - 14));
    store_day(span.path(), "2026-12-14", Some(&gzipped(DECEMBER_14)));
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    scans_seen(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    ticks_until(&app, 8).await;
    let freezes_before = audited(&app, "nse_freezes_read").await.len();
    for forget in [
        "delete from tick_sizes",
        "delete from settings where key = 'nse_ticks_read'",
    ] {
        sqlx::query(forget).execute(&app.pool).await.unwrap();
    }
    let before = audited(&app, "nse_ticks_read").await.len();
    assert_eq!(ticks_until(&app, 8).await, december_14(first));
    looked_again(&app).await;
    looked_again(&app).await;
    let read = audited(&app, "nse_ticks_read").await;
    assert_eq!(read.len(), before + 1, "{read:?}");
    let day = json!({ "date": "2026-12-14", "added": 8, "unknown": unknown() });
    assert_eq!(read[before]["days"], json!([day]));
    assert_eq!(read[before]["refused"], json!([]));
    assert_eq!(
        audited(&app, "nse_freezes_read").await.len(),
        freezes_before
    );
    app.stop().await;
}
