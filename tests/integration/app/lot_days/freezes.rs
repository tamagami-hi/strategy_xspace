use super::*;
use crate::lot_refresh::audited;
use reqwest::Method;
use serde_json::{Value, json};

const DECEMBER_14: &str = include_str!("../../../fixtures/lot_days/NSE_FO_contract_14122026.csv");
const FREEZES: &str = "/api/v1/admin/freeze-quantities";

type Freeze = (String, String, i64, Date, String, bool);

async fn freezes(app: &TestApp) -> Vec<Freeze> {
    sqlx::query_as(
        "select underlying, instrument_kind, freeze_qty, effective_from, source, verified \
         from freeze_quantities order by 1, 2, 4",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn freezes_until(app: &TestApp, count: usize) -> Vec<Freeze> {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    loop {
        let found = freezes(app).await;
        if found.len() == count {
            return found;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "{} freeze rows, not {count}: {found:?}",
            found.len()
        );
        looked_again(app).await;
    }
}

fn imported(underlying: &str, kind: &str, freeze: i64, day: Date) -> Freeze {
    let (date, month, year) = (day.day(), u8::from(day.month()), day.year());
    let source = format!("nse NSE_FO_contract_{date:02}{month:02}{year}.csv.gz {day}");
    (
        underlying.to_string(),
        kind.to_string(),
        freeze,
        day,
        source,
        true,
    )
}

fn december_14(day: Date) -> Vec<Freeze> {
    [
        ("BANKNIFTY", "index_future", 600),
        ("BANKNIFTY", "index_option", 600),
        ("FINNIFTY", "index_option", 1_200),
        ("INFY", "stock_option", 8_000),
        ("MIDCPNIFTY", "index_option", 2_800),
        ("NIFTY", "index_future", 1_800),
        ("NIFTY", "index_option", 1_800),
        ("RELIANCE", "stock_option", 10_000),
    ]
    .into_iter()
    .map(|(underlying, kind, freeze)| imported(underlying, kind, freeze, day))
    .collect()
}

fn unknown() -> Value {
    json!([
        { "underlying": "INFY", "instrument_kind": "stock_future" },
        { "underlying": "RELIANCE", "instrument_kind": "stock_future" },
    ])
}

#[tokio::test]
async fn each_day_s_file_enters_a_freeze_quantity_where_it_changes_and_a_hand_row_stands() {
    let (span, first) = (TempDir::new().unwrap(), date!(2026 - 12 - 14));
    store_day(span.path(), "2026-12-14", Some(&gzipped(DECEMBER_14)));
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    scans_seen(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    assert_eq!(freezes_until(&app, 8).await, december_14(first));
    let note: String = sqlx::query_scalar("select distinct note from freeze_quantities")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(note.starts_with("MaxTradQty less one"), "{note}");
    let read = audited(&app, "nse_lots_read").await;
    let entered = json!({ "added": 8, "hand_rows_stand": [], "unknown": unknown() });
    assert_eq!(read[0]["freezes"], entered, "{read:?}");
    let admin = app.admin().await;
    let hand = json!({"underlying": "NIFTY", "instrument_kind": "index_option",
                      "freeze_qty": 1_700, "effective_from": "2026-12-16"});
    let hand = app.call(Method::POST, FREEZES, &admin, Some(hand)).await;
    assert_eq!(hand.status, 201, "{}", hand.text);
    store_day(span.path(), "2026-12-15", Some(&gzipped(DECEMBER_14)));
    let raised = DECEMBER_14
        .replace(",6.010000E+02,", ",9.010000E+02,")
        .replace(",1.801000E+03,", ",1.901000E+03,");
    store_day(span.path(), "2026-12-16", Some(&gzipped(&raised)));
    looked_again(&app).await;
    files_read(&app, "nse", 3).await;
    let third = date!(2026 - 12 - 16);
    let mut expected = december_14(first);
    expected.extend([
        imported("BANKNIFTY", "index_future", 900, third),
        imported("BANKNIFTY", "index_option", 900, third),
        imported("NIFTY", "index_future", 1_900, third),
    ]);
    let by_hand = (
        "NIFTY".to_string(),
        "index_option".to_string(),
        1_700,
        third,
        "entered by admin".to_string(),
        false,
    );
    expected.push(by_hand);
    expected.sort_by(|one, other| (&one.0, &one.1, one.3).cmp(&(&other.0, &other.1, other.3)));
    assert_eq!(freezes_until(&app, 12).await, expected);
    let read = audited(&app, "nse_lots_read").await;
    let unchanged = json!({ "added": 0, "hand_rows_stand": [], "unknown": unknown() });
    assert_eq!(read[1]["freezes"], unchanged, "{read:?}");
    let stands = json!([{ "underlying": "NIFTY", "instrument_kind": "index_option" }]);
    assert_eq!(read[2]["freezes"]["added"], 3, "{read:?}");
    assert_eq!(read[2]["freezes"]["hand_rows_stand"], stands, "{read:?}");
    app.stop().await;
}

#[tokio::test]
async fn days_read_before_freezes_were_imported_are_read_once_more_for_them() {
    let (span, first) = (TempDir::new().unwrap(), date!(2026 - 12 - 14));
    store_day(span.path(), "2026-12-14", Some(&gzipped(DECEMBER_14)));
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    scans_seen(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    freezes_until(&app, 8).await;
    for forget in [
        "delete from freeze_quantities",
        "delete from settings where key = 'nse_freezes_read'",
    ] {
        sqlx::query(forget).execute(&app.pool).await.unwrap();
    }
    let before = audited(&app, "nse_freezes_read").await.len();
    assert_eq!(freezes_until(&app, 8).await, december_14(first));
    looked_again(&app).await;
    looked_again(&app).await;
    let read = audited(&app, "nse_freezes_read").await;
    assert_eq!(read.len(), before + 1, "{read:?}");
    let day = json!({ "date": "2026-12-14", "added": 8, "hand_rows_stand": [],
                      "unknown": unknown() });
    assert_eq!(read[before]["days"], json!([day]));
    assert_eq!(read[before]["refused"], json!([]));
    app.stop().await;
}

#[tokio::test]
async fn the_one_time_pass_waits_while_no_stored_nse_file_is_listed() {
    let span = TempDir::new().unwrap();
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    scans_seen(&app).await;
    looked_again(&app).await;
    looked_again(&app).await;
    let flagged: i64 =
        sqlx::query_scalar("select count(*) from settings where key = 'nse_freezes_read'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(flagged, 0);
    assert_eq!(audited(&app, "nse_freezes_read").await, Vec::<Value>::new());
    app.stop().await;
}
