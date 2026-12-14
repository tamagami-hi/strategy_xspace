use super::*;
use crate::lot_refresh::{FRIDAY_NINE, audited, lot_archive};
use serde_json::json;
use ssp_app::admin::stock_seed::seed;
use ssp_app::clock::Clock;

const NOVEMBER_24: Date = date!(2026 - 11 - 24);
const DECEMBER_29: Date = date!(2026 - 12 - 29);
const OCTOBER_29: Date = date!(2026 - 10 - 29);

type Kept = (String, String, Option<Date>, i32, String, String);

async fn kept_rows(app: &TestApp) -> Vec<Kept> {
    sqlx::query_as(
        "select underlying, instrument_kind, expiry, lot_size, file_name, file_sha256 \
         from lot_days where source = 'nse' order by 1, 2, 3",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

fn nse_row(kind: &'static str, symbol: &'static str, expiry: Date, lot: i32) -> NseRow<'static> {
    NseRow {
        kind,
        symbol,
        expiry,
        lot,
    }
}

async fn as_the_release_before_read_it(app: &TestApp) {
    sqlx::query("delete from lot_days where instrument_kind = 'stock_option'")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query(
        "update lot_days set lot_size = 401 \
         where underlying = 'RELIANCE' and instrument_kind = 'stock_future'",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query("update lot_files set lots = 3 where source = 'nse'")
        .execute(&app.pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn the_seed_step_reads_every_stored_nse_day_once_more_adding_only_what_is_missing() {
    let (archive, span) = (lot_archive(), TempDir::new().unwrap());
    let rows = [
        nse_row("OPTIDX", "NIFTY", NOVEMBER_24, 65),
        nse_row("FUTIDX", "NIFTY", NOVEMBER_24, 65),
        nse_row("FUTSTK", "RELIANCE", DECEMBER_29, 400),
        nse_row("OPTSTK", "RELIANCE", DECEMBER_29, 400),
    ];
    let file = gzipped(&nse_text(&rows));
    store_day(span.path(), "2026-10-29", Some(&file));
    let app = app_with_span(FRIDAY_NINE, archive.path(), span.path(), None).await;
    registered(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    as_the_release_before_read_it(&app).await;
    let before = kept_rows(&app).await;
    assert_eq!(before.len(), 3, "{before:?}");
    looked_again(&app).await;
    assert_eq!(kept_rows(&app).await, before);
    seed(&app.pool, app.clock.now()).await.unwrap();
    let wanted = InForce {
        underlying: "RELIANCE",
        kind: InstrumentKind::StockOption,
        expiry: DECEMBER_29,
        lot: 400,
    };
    kept_until(&app, wanted).await;
    let name = "NSE_FO_contract_29102026.csv.gz".to_string();
    let added = (
        "RELIANCE".to_string(),
        "stock_option".to_string(),
        Some(DECEMBER_29),
        400,
        name,
        sha256(&file),
    );
    let mut expected = before.clone();
    expected.push(added);
    expected.sort();
    assert_eq!(kept_rows(&app).await, expected);
    let counted: i32 = sqlx::query_scalar("select lots from lot_files where day = $1")
        .bind(OCTOBER_29)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(counted, 4);
    let reread = audited(&app, "nse_lots_reread").await;
    assert_eq!(reread.len(), 1, "{reread:?}");
    let days = json!([{ "date": "2026-10-29", "added": 1 }]);
    assert_eq!(reread[0]["days"], days);
    assert_eq!(reread[0]["refused"], json!([]));
    looked_again(&app).await;
    looked_again(&app).await;
    assert_eq!(audited(&app, "nse_lots_reread").await.len(), 1);
    assert_eq!(kept_rows(&app).await, expected);
    app.stop().await;
}
