use super::*;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::jobs::lot_days::LotDays;
use ssp_app::jobs::split_proposals::propose;
use std::sync::Arc;

type Proposed = (String, Date, i32, i32, String, String, bool);

async fn proposed(app: &TestApp) -> Vec<Proposed> {
    sqlx::query_as(
        "select symbol, first_day, new_shares, old_shares, kind, source, \
         confirmed_at is null and entered_by is null from stock_splits \
         where removed_at is null order by first_day, symbol",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

fn lots(symbol: &'static str, near: i32, far: i32) -> [NseRow<'static>; 3] {
    let (december, january) = (date!(2026 - 12 - 29), date!(2027 - 01 - 26));
    [
        ("FUTSTK", december, near),
        ("OPTSTK", december, near),
        ("FUTSTK", january, far),
    ]
    .map(|(kind, expiry, lot)| NseRow {
        kind,
        symbol,
        expiry,
        lot,
    })
}

fn store(span: &Path, day: &str, [techm, bosch, far, revised, halved]: [[i32; 2]; 5]) {
    let nifty = ["OPTIDX", "FUTIDX"].map(|kind| NseRow {
        kind,
        symbol: "NIFTY",
        expiry: date!(2026 - 12 - 29),
        lot: 65,
    });
    let rows: Vec<NseRow<'_>> = [
        lots("TECHM", techm[0], techm[1]),
        lots("BOSCHLTD", bosch[0], bosch[1]),
        lots("RELIANCE", far[0], far[1]),
        lots("INFY", revised[0], revised[1]),
        lots("ABCAPITAL", halved[0], halved[1]),
    ]
    .into_iter()
    .flatten()
    .chain(nifty)
    .collect();
    store_day(span, day, Some(&gzipped(&nse_text(&rows))));
}

fn row(symbol: &str, first_day: Date, ratio: (i32, i32), file: &str) -> Proposed {
    let (new, old, kind) = (ratio.0, ratio.1, "split".to_string());
    (symbol.into(), first_day, new, old, kind, file.into(), true)
}

#[tokio::test]
async fn a_lot_changed_on_every_living_contract_is_proposed_once_for_the_next_session() {
    let span = TempDir::new().unwrap();
    let before = [[600, 600], [25, 25], [500, 500], [700, 700], [3_100, 3_100]];
    let bonus = [
        [1_200, 1_200],
        [25, 25],
        [500, 250],
        [475, 475],
        [1_550, 1_550],
    ];
    let split = [
        [1_200, 1_200],
        [500, 500],
        [500, 250],
        [475, 475],
        [1_550, 1_550],
    ];
    store(span.path(), "2026-11-26", before);
    store(span.path(), "2026-11-27", bonus);
    store(span.path(), "2026-12-21", bonus);
    store(span.path(), "2026-12-22", split);
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    scans_seen(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 4).await;
    looked_again(&app).await;
    let techm = "nse NSE_FO_contract_27112026.csv.gz 2026-11-27";
    let bosch = "nse NSE_FO_contract_22122026.csv.gz 2026-12-22";
    let expected = [
        row("TECHM", date!(2026 - 11 - 30), (2, 1), techm),
        row("BOSCHLTD", date!(2026 - 12 - 23), (20, 1), bosch),
    ];
    assert_eq!(proposed(&app).await, expected);
    let note: String = sqlx::query_scalar("select note from stock_splits where symbol = 'TECHM'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(
        note.contains("from 600 (file of 2026-11-26) to 1200"),
        "{note}"
    );
    assert!(note.contains("no price step was checked"), "{note}");
    let told: Vec<Value> = audited(&app, "stock_split_proposed").await;
    assert_eq!(told.len(), 2);
    assert_eq!(told[0]["symbol"], json!("TECHM"));
    let now = app.clock.now();
    assert_eq!(propose(&app.pool, now).await.unwrap(), 0);
    sqlx::query("update stock_splits set removed_at = now() where symbol = 'TECHM'")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("update stock_splits set first_day = '2026-12-22' where symbol = 'BOSCHLTD'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(propose(&app.pool, now).await.unwrap(), 0);
    sqlx::query("delete from stock_splits")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(propose(&app.pool, now).await.unwrap(), 2);
    app.stop().await;
}

#[tokio::test]
async fn a_start_after_every_file_was_read_still_proposes_from_the_stored_days() {
    let app = TestApp::start().await;
    let clock = app.clock.clone();
    let (database, pool) = app.stop_serving().await;
    sqlx::query(
        "insert into lot_days (day, source, underlying, instrument_kind, expiry, lot_size, \
         file_name, file_sha256) values \
         ('2026-12-21', 'nse', 'BOSCHLTD', 'stock_future', '2026-12-29', 25, 'one', ''), \
         ('2026-12-22', 'nse', 'BOSCHLTD', 'stock_future', '2026-12-29', 500, 'two', ''), \
         ('2026-12-22', 'dhan', 'BOSCHLTD', 'stock_future', '2026-12-29', 25, 'three', '')",
    )
    .execute(&pool)
    .await
    .unwrap();
    let reader = Arc::new(LotDays {
        pool: pool.clone(),
        span: None,
        catalogues: Arc::default(),
        sources: Sources {
            archive: fixtures(),
            candles: None,
        },
        clock,
    });
    let watching = tokio::spawn(reader.watch(Wait::from_millis(20)));
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    let found: Vec<(String, Date)> = loop {
        let found = sqlx::query_as("select symbol, first_day from stock_splits")
            .fetch_all(&pool)
            .await
            .unwrap();
        if !found.is_empty() || tokio::time::Instant::now() > deadline {
            break found;
        }
        tokio::time::sleep(Wait::from_millis(20)).await;
    };
    watching.abort();
    let _ = watching.await;
    assert_eq!(found, [("BOSCHLTD".to_string(), date!(2026 - 12 - 23))]);
    database.drop(Some(pool)).await;
}
