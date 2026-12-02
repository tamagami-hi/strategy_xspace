use super::*;
use crate::lot_refresh::{FILE, FRIDAY_NINE, lot_archive, once_ended, served};
use axum::http::StatusCode;
use reqwest::Method;
use serde_json::json;
use ssp_app::db::tables;
use ssp_app::jobs::lot_master::read_master;
use ssp_app::jobs::lot_plan::{Change, planned};
use ssp_core::registry::key::SecurityKind;
use ssp_core::registry::log::{LOG_FILE, read_log};
use ssp_core::tables::{InstrumentKind, LotSizeRow, lot_size_in_force};
use std::collections::BTreeMap;

const OTHER_DAY: Date = date!(2026 - 10 - 29);

fn reliance(expiry: Date, lot: i32) -> NseRow<'static> {
    NseRow {
        kind: "FUTSTK",
        symbol: "RELIANCE",
        expiry,
        lot,
    }
}

fn nifty(kind: &'static str) -> NseRow<'static> {
    NseRow {
        kind,
        symbol: "NIFTY",
        expiry: date!(2026 - 11 - 24),
        lot: 65,
    }
}

fn applied(mut rows: Vec<LotSizeRow>, changes: &[Change]) -> Vec<LotSizeRow> {
    for change in changes {
        match change {
            Change::Add {
                underlying,
                kind,
                lot_size,
                first_expiry,
            } => rows.push(LotSizeRow {
                id: 0,
                underlying: underlying.clone(),
                instrument_kind: *kind,
                lot_size: *lot_size,
                first_expiry: *first_expiry,
                verified: true,
            }),
            Change::Correct { id, lot_size, .. } => rows
                .iter_mut()
                .filter(|row| row.id == *id)
                .for_each(|row| row.lot_size = *lot_size),
        }
    }
    rows
}

type Contracts = Vec<(InstrumentKind, String, Date)>;

fn registered_contracts(app: &TestApp) -> Contracts {
    let folder = ssp_app::jobs::registry::folder(app.data_path());
    let bytes = std::fs::read(folder.join(LOG_FILE)).unwrap();
    let registry = read_log(&bytes).registry;
    let kind_of = |kind: SecurityKind| match kind {
        SecurityKind::IndexOption => Some(InstrumentKind::IndexOption),
        SecurityKind::IndexFuture => Some(InstrumentKind::IndexFuture),
        SecurityKind::StockFuture => Some(InstrumentKind::StockFuture),
        SecurityKind::Stock => Some(InstrumentKind::Equity),
        SecurityKind::IndexSpot | SecurityKind::IndiaVix => None,
    };
    registry
        .keys()
        .filter_map(|(_, key)| {
            let kind = kind_of(key.kind())?;
            Some((
                kind,
                key.symbol().to_string(),
                key.expiry().unwrap_or(OTHER_DAY),
            ))
        })
        .collect()
}

fn lots_read(rows: &[LotSizeRow], contracts: &Contracts) -> BTreeMap<String, Option<i32>> {
    contracts
        .iter()
        .map(|(kind, symbol, on)| {
            let found = lot_size_in_force(rows, symbol, *kind, *on).map(|row| row.lot_size);
            (format!("{}:{symbol}:{on}", kind.name()), found)
        })
        .collect()
}

#[tokio::test]
async fn a_run_reads_the_lot_it_read_before_for_every_fixture_contract() {
    let url = served(StatusCode::OK, FILE).await;
    let (archive, span) = (lot_archive(), TempDir::new().unwrap());
    store_day(span.path(), "2026-10-29", Some(&gzipped(NSE_FIXTURE)));
    let app = app_with_span(START, archive.path(), span.path(), Some(&url)).await;
    registered(&app).await;
    let seeded = tables::lot_sizes(&app.pool).await.unwrap();
    let monday = date!(2026 - 11 - 02);
    let master = read_master(FILE.as_bytes()).unwrap();
    let before = applied(seeded.clone(), &planned(&seeded, &master, monday).changes);
    app.clock.advance(Duration::hours(39));
    files_read(&app, "nse", 1).await;
    once_ended(&app, 1).await;
    let after = tables::lot_sizes(&app.pool).await.unwrap();
    let contracts = registered_contracts(&app);
    assert!(contracts.len() > 200, "{} contracts", contracts.len());
    let (was, is) = (
        lots_read(&before, &contracts),
        lots_read(&after, &contracts),
    );
    let differ: Vec<_> = was
        .iter()
        .filter(|(key, lot)| is.get(*key) != Some(lot))
        .collect();
    assert!(differ.is_empty(), "{differ:?}");
    assert_eq!(is["stock_future:RELIANCE:2027-01-26"], Some(250));
    assert_eq!(is["equity:RELIANCE:2026-10-29"], Some(1));
    app.stop().await;
}

#[tokio::test]
async fn nse_stands_over_dhan_and_a_difference_is_a_listed_audited_disagreement() {
    let url = served(StatusCode::OK, FILE).await;
    let (archive, span) = (lot_archive(), TempDir::new().unwrap());
    let rows = [
        nifty("OPTIDX"),
        nifty("FUTIDX"),
        reliance(date!(2026 - 11 - 24), 500),
        reliance(date!(2026 - 12 - 29), 400),
    ];
    store_day(span.path(), "2026-10-30", Some(&gzipped(&nse_text(&rows))));
    let app = app_with_span(FRIDAY_NINE, archive.path(), span.path(), Some(&url)).await;
    registered(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    once_ended(&app, 1).await;
    let admin = app.admin().await;
    let path = "/api/v1/admin/lot-days/2026-10-30?disagreeing=true";
    let reply = app.call(Method::GET, path, &admin, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let disagreement = json!({
        "underlying": "RELIANCE", "instrument_kind": "stock_future",
        "expiry_date": "2026-12-29", "lot_size": 400, "source": "nse",
        "nse_lot": 400, "nse_date": "2026-10-30", "dhan_lot": 500, "disagrees": true,
    });
    assert_eq!(reply.body["items"], json!([disagreement]));
    assert_eq!(reply.body["total"], 1);
    let audited = audited(&app, "lot_sources_disagree").await;
    assert_eq!(audited.len(), 1, "{audited:?}");
    assert_eq!(audited[0]["contracts"][0]["dhan_lot"], 500);
    let rows = tables::lot_sizes(&app.pool).await.unwrap();
    let stock = InstrumentKind::StockFuture;
    let in_force = |on| lot_size_in_force(&rows, "RELIANCE", stock, on).map(|row| row.lot_size);
    assert_eq!(in_force(date!(2026 - 12 - 29)), Some(400));
    assert_eq!(in_force(date!(2027 - 01 - 26)), Some(250));
    let whole = app
        .call(
            Method::GET,
            "/api/v1/admin/lot-days/2026-10-30",
            &admin,
            None,
        )
        .await;
    let items = whole.body["items"].as_array().unwrap();
    let from_dhan = |underlying: &str, kind: &str| {
        items.iter().any(|item| {
            item["underlying"] == underlying
                && item["instrument_kind"] == kind
                && item["source"] == "dhan"
                && item["nse_lot"].is_null()
        })
    };
    assert!(from_dhan("SENSEX", "index_option"), "{items:?}");
    assert!(from_dhan("RELIANCE", "equity"), "{items:?}");
    app.stop().await;
}

#[tokio::test]
async fn nse_stands_over_a_newer_dhan_day_and_the_difference_is_listed_and_audited() {
    let url = served(StatusCode::OK, FILE).await;
    let (archive, span) = (lot_archive(), TempDir::new().unwrap());
    let rows = [
        nifty("OPTIDX"),
        nifty("FUTIDX"),
        reliance(date!(2026 - 11 - 24), 500),
        reliance(date!(2026 - 12 - 29), 400),
    ];
    store_day(span.path(), "2026-10-29", Some(&gzipped(&nse_text(&rows))));
    let app = app_with_span(FRIDAY_NINE, archive.path(), span.path(), Some(&url)).await;
    registered(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 1).await;
    once_ended(&app, 1).await;
    let rows = tables::lot_sizes(&app.pool).await.unwrap();
    let stock = InstrumentKind::StockFuture;
    let in_force = |on| lot_size_in_force(&rows, "RELIANCE", stock, on).map(|row| row.lot_size);
    assert_eq!(in_force(date!(2026 - 12 - 29)), Some(400));
    let admin = app.admin().await;
    let path = "/api/v1/admin/lot-days/2026-10-30?disagreeing=true";
    let reply = app.call(Method::GET, path, &admin, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let disagreement = json!({
        "underlying": "RELIANCE", "instrument_kind": "stock_future",
        "expiry_date": "2026-12-29", "lot_size": 400, "source": "nse",
        "nse_lot": 400, "nse_date": "2026-10-29", "dhan_lot": 500, "disagrees": true,
    });
    assert_eq!(reply.body["items"], json!([disagreement]));
    let audited = audited(&app, "lot_sources_disagree").await;
    assert_eq!(audited.len(), 1, "{audited:?}");
    assert_eq!(audited[0]["contracts"][0]["dhan_date"], "2026-10-30");
    assert_eq!(audited[0]["contracts"][0]["nse_lot"], 400);
    assert_eq!(audited[0]["contracts"][0]["nse_date"], "2026-10-29");
    assert_eq!(audited[0]["contracts"][0]["dhan_lot"], 500);
    let coverage = app
        .call(Method::GET, "/api/v1/admin/lot-days", &admin, None)
        .await;
    let today = coverage.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|day| day["date"] == "2026-10-30")
        .cloned()
        .unwrap();
    assert_eq!(today["disagreements"], 1, "{today}");
    app.stop().await;
}
