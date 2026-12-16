use super::*;
use crate::lot_refresh::{FILE, FRIDAY_NINE, lot_archive, once_ended, served};
use axum::http::StatusCode;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::admin::stock_seed::seed;
use ssp_app::clock::Clock;
use ssp_core::tables::{InstrumentKind, lot_size_in_force};

const NOVEMBER_24: Date = date!(2026 - 11 - 24);
const DECEMBER_29: Date = date!(2026 - 12 - 29);
const JANUARY_26: Date = date!(2027 - 01 - 26);
const NEW_BOARD_LOT: usize = 9;

fn row(kind: &'static str, symbol: &'static str, expiry: Date, lot: i32) -> NseRow<'static> {
    NseRow {
        kind,
        symbol,
        expiry,
        lot,
    }
}

fn with_board_lot(text: &str, line: usize, board: i32) -> String {
    let changed = |(at, written): (usize, &str)| {
        if at != line {
            return written.to_string();
        }
        let mut cells: Vec<String> = written.split(',').map(str::to_string).collect();
        cells[NEW_BOARD_LOT] = board.to_string();
        cells.join(",")
    };
    let lines: Vec<String> = text.lines().enumerate().map(changed).collect();
    format!("{}\n", lines.join("\n"))
}

async fn december_future(app: &TestApp, admin: &crate::app::Auth, day: &str) -> Value {
    let path = format!("/api/v1/admin/lot-days/{day}?underlying=RELIANCE");
    let reply = app.call(Method::GET, &path, admin, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let items = reply.body["items"].as_array().unwrap();
    let found = items.iter().find(|item| {
        item["instrument_kind"] == "stock_future" && item["expiry_date"] == "2026-12-29"
    });
    found.cloned().unwrap_or(Value::Null)
}

#[tokio::test]
async fn on_a_day_with_no_dhan_file_nse_stands_where_its_two_lots_agree_and_nowhere_else() {
    let url = served(StatusCode::OK, FILE).await;
    let (archive, span) = (lot_archive(), TempDir::new().unwrap());
    let rows = [
        row("OPTIDX", "NIFTY", NOVEMBER_24, 65),
        row("FUTIDX", "NIFTY", NOVEMBER_24, 65),
        row("FUTSTK", "RELIANCE", NOVEMBER_24, 500),
        row("FUTSTK", "RELIANCE", DECEMBER_29, 400),
        reliance_option(),
        row("OPTIDX", "NIFTY", JANUARY_26, 75),
    ];
    let text = with_board_lot(&nse_text(&rows), rows.len(), 65);
    store_day(span.path(), "2026-11-02", Some(&gzipped(&text)));
    let app = app_with_span(FRIDAY_NINE, archive.path(), span.path(), Some(&url)).await;
    scans_seen(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    once_ended(&app, 1).await;
    let monday_lot = InForce {
        underlying: "RELIANCE",
        kind: InstrumentKind::StockFuture,
        expiry: DECEMBER_29,
        lot: 400,
    };
    let sizes = kept_until(&app, monday_lot).await;
    let in_force = |underlying, kind, on| {
        lot_size_in_force(&sizes, underlying, kind, on).map(|row| row.lot_size)
    };
    let (option, stock) = (InstrumentKind::IndexOption, InstrumentKind::StockFuture);
    assert_eq!(in_force("RELIANCE", stock, DECEMBER_29), Some(400));
    assert_eq!(in_force("NIFTY", option, JANUARY_26), Some(65));
    let unequal_kept: i64 = sqlx::query_scalar(
        "select count(*) from lot_days where underlying = 'NIFTY' and expiry = '2027-01-26'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(unequal_kept, 0);
    let read = audited(&app, "nse_lots_read").await;
    let unequal = json!([{
        "underlying": "NIFTY", "instrument_kind": "index_option", "expiry_date": "2027-01-26",
    }]);
    assert_eq!(read[0]["unequal"], unequal, "{read:?}");
    let admin = app.admin().await;
    let monday = json!({
        "underlying": "RELIANCE", "instrument_kind": "stock_future",
        "expiry_date": "2026-12-29", "lot_size": 400, "source": "nse",
        "nse_lot": 400, "nse_date": "2026-11-02", "dhan_lot": null, "disagrees": false,
    });
    assert_eq!(december_future(&app, &admin, "2026-11-02").await, monday);
    let friday = json!({
        "underlying": "RELIANCE", "instrument_kind": "stock_future",
        "expiry_date": "2026-12-29", "lot_size": 500, "source": "dhan",
        "nse_lot": null, "nse_date": null, "dhan_lot": 500, "disagrees": false,
    });
    assert_eq!(december_future(&app, &admin, "2026-10-30").await, friday);
    let coverage = app
        .call(Method::GET, "/api/v1/admin/lot-days", &admin, None)
        .await;
    let days = coverage.body["items"].as_array().unwrap();
    let stands = |date: &str| {
        let day = days.iter().find(|day| day["date"] == date).unwrap();
        day["stands"].clone()
    };
    assert_eq!(stands("2026-11-02"), "nse", "{days:?}");
    assert_eq!(stands("2026-10-30"), "dhan", "{days:?}");
    app.stop().await;
}

#[tokio::test]
async fn nse_s_stock_option_lot_reaches_lot_sizes_only_after_the_seed_step() {
    let (archive, span) = (lot_archive(), TempDir::new().unwrap());
    let rows = [
        row("OPTIDX", "NIFTY", NOVEMBER_24, 65),
        row("FUTIDX", "NIFTY", NOVEMBER_24, 65),
        row("FUTSTK", "RELIANCE", DECEMBER_29, 400),
        row("OPTSTK", "RELIANCE", DECEMBER_29, 400),
    ];
    store_day(span.path(), "2026-10-29", Some(&gzipped(&nse_text(&rows))));
    let app = app_with_span(FRIDAY_NINE, archive.path(), span.path(), None).await;
    scans_seen(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    let future = InForce {
        underlying: "RELIANCE",
        kind: InstrumentKind::StockFuture,
        expiry: DECEMBER_29,
        lot: 400,
    };
    let sizes = kept_until(&app, future).await;
    let option = InstrumentKind::StockOption;
    assert_eq!(
        lot_size_in_force(&sizes, "RELIANCE", option, DECEMBER_29),
        None
    );
    seed(&app.pool, app.clock.now()).await.unwrap();
    let wanted = InForce {
        underlying: "RELIANCE",
        kind: option,
        expiry: DECEMBER_29,
        lot: 400,
    };
    kept_until(&app, wanted).await;
    let source: String = sqlx::query_scalar(
        "select source from lot_sizes where instrument_kind = 'stock_option' \
         and underlying = 'RELIANCE'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(source, "nse NSE_FO_contract_29102026.csv.gz 2026-10-29");
    app.stop().await;
}
