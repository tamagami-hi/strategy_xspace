use crate::db::{TestDatabase, drop_role};
use sqlx::PgPool;
use sqlx::postgres::PgConnectOptions;
use ssp_app::catalogue::{Catalogues, Sources};
use ssp_app::config::Secret;
use ssp_app::db::feed_role::{FeedLogin, ensure};
use ssp_app::db::source_days;
use ssp_core::catalogue::build::Query;
use ssp_core::scan::ScanRecord;
use ssp_core::scan::archive::{ArchiveSource, list_archive};
use ssp_feed::http::Tables;
use ssp_feed::refresh::{Listing, catalogue, listing_of, tables_of};
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use uuid::Uuid;

const PASSWORD: &str = "the feed's password in a test";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn fixture_records() -> Vec<ScanRecord> {
    let matrices = tempfile::tempdir().unwrap();
    std::fs::create_dir(matrices.path().join("INDICES")).unwrap();
    for file in [
        "INDICES_FnO/2026-10-29.bin.zst",
        "STOCKS/2026-10-29.bin.zst",
        "STOCKS/2026-10-29.p2.bin.zst",
    ] {
        let to = matrices.path().join(file);
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::copy(fixtures().join("matrix").join(file), to).unwrap();
    }
    let mut records = Vec::new();
    for archive in [fixtures().join("archive"), matrices.path().to_path_buf()] {
        let listing = list_archive(&archive).unwrap();
        records.extend(listing.by_date.values().flatten().map(ArchiveSource::scan));
    }
    records
}

#[tokio::test]
async fn with_the_feeds_grants_alone_it_reads_its_tables_and_answers_the_apps_catalogue() {
    let role = format!("ssp_feed_{}", Uuid::now_v7().simple());
    let (database, pool) = TestDatabase::migrated().await;
    let login = FeedLogin {
        role: role.clone(),
        password: Secret(PASSWORD.to_string()),
    };
    ensure(&pool, &login).await.unwrap();
    assert!(database.url.contains(database.name()));
    let options: PgConnectOptions = database.url.parse().unwrap();
    let feed_pool = PgPool::connect_with(options.username(&role).password(PASSWORD))
        .await
        .unwrap();
    let tables = tables_of(&feed_pool, &Tables::default()).await.unwrap();
    assert!(!tables.sessions.is_empty());
    assert!(!tables.lot_sizes.is_empty());
    assert!(!tables.charges.is_empty());
    let archive = fixtures().join("archive");
    for record in fixture_records() {
        source_days::put(&pool, &record, OffsetDateTime::UNIX_EPOCH)
            .await
            .unwrap();
    }
    let tables = tables_of(&feed_pool, &tables).await.unwrap();
    assert!(!tables.scanned.matrix.names().is_empty());
    let Listing { days, .. } = listing_of(&archive, 0).unwrap();
    let catalogues = Catalogues::default();
    let sources = Sources {
        archive: archive.clone(),
        candles: None,
    };
    let now = OffsetDateTime::from_unix_timestamp(1_793_245_500).unwrap();
    catalogues.rebuild(&pool, &sources, now).await.unwrap();
    for include_untrusted_days in [false, true] {
        let query = Query {
            from: None,
            to: None,
            include_untrusted_days,
        };
        let from_app = catalogues.answer(&query).unwrap();
        let listing = Listing {
            days: days.clone(),
            built_ts: from_app.as_of_ts,
        };
        let answered = catalogue(&listing, &tables, &query).unwrap();
        assert_eq!(answered, serde_json::to_value(&from_app).unwrap());
    }
    feed_pool.close().await;
    database.drop(Some(pool)).await;
    drop_role(&role).await;
}

#[tokio::test]
async fn scan_records_reload_only_when_their_count_or_newest_scan_changes() {
    use ssp_core::instrument::InstrumentKey;
    use ssp_core::scan::{Holding, ScanKind, ScanState};
    let role = format!("ssp_feed_{}", Uuid::now_v7().simple());
    let (database, pool) = TestDatabase::migrated().await;
    let login = FeedLogin {
        role: role.clone(),
        password: Secret(PASSWORD.to_string()),
    };
    ensure(&pool, &login).await.unwrap();
    let options: PgConnectOptions = database.url.parse().unwrap();
    let feed_pool = PgPool::connect_with(options.username(&role).password(PASSWORD))
        .await
        .unwrap();
    let held = |key: &str| Holding {
        key: InstrumentKey::parse(key).unwrap(),
        kite_token: None,
        lot: None,
    };
    let date = time::macros::date!(2026 - 10 - 29);
    let (kind, state) = (ScanKind::ArchiveMatrix, ScanState::Accepted);
    let record = ScanRecord {
        holdings: Some(vec![held("EQ:NSE:RELIANCE")]),
        ..ScanRecord::unread(date, "STOCKS".to_string(), kind, state)
    };
    source_days::put(&pool, &record, OffsetDateTime::UNIX_EPOCH)
        .await
        .unwrap();
    let names = |tables: &Tables| {
        tables
            .scanned
            .matrix
            .names()
            .into_iter()
            .collect::<Vec<_>>()
    };
    let first = tables_of(&feed_pool, &Tables::default()).await.unwrap();
    assert_eq!(names(&first), ["RELIANCE"]);
    sqlx::query(
        "update source_days set holdings = '[{\"key\":\"EQ:NSE:TCS\"}]'::jsonb \
         where date = $1 and source = 'STOCKS'",
    )
    .bind(date)
    .execute(&pool)
    .await
    .unwrap();
    let second = tables_of(&feed_pool, &first).await.unwrap();
    assert_eq!(names(&second), ["RELIANCE"]);
    sqlx::query("update source_days set scanned_at = scanned_at + interval '1 second'")
        .execute(&pool)
        .await
        .unwrap();
    let third = tables_of(&feed_pool, &second).await.unwrap();
    assert_eq!(names(&third), ["TCS"]);
    feed_pool.close().await;
    database.drop(Some(pool)).await;
    drop_role(&role).await;
}

#[tokio::test]
async fn with_the_candle_files_the_feed_marks_minutes_as_the_app_does() {
    use ssp_app::http::stock_lists::StockLists as AppLists;
    use ssp_core::candles::calendar::{chain_underlyings, index_days};
    use ssp_core::catalogue::sources::{stock_minutes, with_minutes, with_stock_minutes};
    use ssp_core::scan::candles::equity_record;
    use ssp_feed::minute_sources::{minute_catalogue, walk_minutes};
    use ssp_feed::stock_lists::StockLists as FeedLists;
    use std::sync::Arc;
    use std::time::Duration;
    use time::macros::date;
    let role = format!("ssp_feed_{}", Uuid::now_v7().simple());
    let (database, pool) = TestDatabase::migrated().await;
    let login = FeedLogin {
        role: role.clone(),
        password: Secret(PASSWORD.to_string()),
    };
    ensure(&pool, &login).await.unwrap();
    let options: PgConnectOptions = database.url.parse().unwrap();
    let feed_pool = PgPool::connect_with(options.username(&role).password(PASSWORD))
        .await
        .unwrap();
    let archive = fixtures().join("archive");
    let candles = fixtures().join("candles/OHLC");
    for record in fixture_records() {
        source_days::put(&pool, &record, OffsetDateTime::UNIX_EPOCH)
            .await
            .unwrap();
    }
    for day in [date!(2024 - 03 - 27), date!(2024 - 03 - 28)] {
        let record = equity_record(&candles, day);
        source_days::put(&pool, &record, OffsetDateTime::UNIX_EPOCH)
            .await
            .unwrap();
    }
    let catalogues = Catalogues::default();
    let sources = Sources {
        archive: archive.clone(),
        candles: Some(candles.clone()),
    };
    let now = OffsetDateTime::from_unix_timestamp(1_793_245_500).unwrap();
    catalogues.rebuild(&pool, &sources, now).await.unwrap();
    let (app_lists, feed_lists) = (
        Arc::new(AppLists::default()),
        Arc::new(FeedLists::default()),
    );
    app_lists.fill(Some(pool.clone()));
    feed_lists.fill(Some(feed_pool.clone()));
    for _ in 0..200 {
        let read = |lists: bool| match lists {
            true => app_lists.read().is_read(date!(2024 - 03 - 28)),
            false => feed_lists.read().is_read(date!(2024 - 03 - 28)),
        };
        if read(true) && read(false) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    let stocks = source_days::every_equity_stock(&feed_pool).await.unwrap();
    let walked = walk_minutes(&candles, &stocks);
    let tables = tables_of(&feed_pool, &Tables::default()).await.unwrap();
    let Listing { days, .. } = listing_of(&archive, 0).unwrap();
    let ranges = [
        Query::default(),
        Query {
            from: Some(date!(2024 - 03 - 28)),
            to: Some(date!(2024 - 03 - 28)),
            include_untrusted_days: false,
        },
    ];
    for query in ranges {
        let mut from_app = catalogues.answer(&query).unwrap();
        let held = |name: &String| {
            let calendar = index_days(&candles, name).unwrap_or_default();
            calendar
                .days
                .iter()
                .any(|day| day.chain && query.holds(day.date))
        };
        let indices: Vec<String> = chain_underlyings(&candles)
            .into_iter()
            .filter(held)
            .collect();
        with_minutes(&mut from_app, &indices);
        let derivatives = catalogues.stock_derivatives().unwrap_or_default();
        let none = Default::default();
        let names = app_lists.read().listed_where(|date| query.holds(date));
        let listed: Vec<_> = names
            .iter()
            .map(|name| {
                stock_minutes(name, derivatives.get(name).unwrap_or(&none), |date| {
                    query.holds(date)
                })
            })
            .collect();
        with_stock_minutes(&mut from_app, &listed);
        let mut expected = serde_json::to_value(&from_app).unwrap();
        expected["equity_days_unread"] = serde_json::json!(app_lists.unread(&candles));
        let listing = Listing {
            days: days.clone(),
            built_ts: from_app.as_of_ts,
        };
        let answered = minute_catalogue(
            (&listing, &tables),
            (Some(candles.as_path()), Some(&walked), &feed_lists),
            &query,
        )
        .unwrap();
        assert_eq!(answered, expected, "{query:?}");
        let entries = answered["underlyings"].as_array().unwrap();
        let tcs = entries
            .iter()
            .find(|entry| entry["name"] == "TCS" && entry["kind"] == "stock")
            .expect("a stock only the EQUITY lists hold is listed");
        assert_eq!(tcs["reasons"][0]["code"], "minutes_only", "{tcs}");
    }
    let narrowed = minute_catalogue(
        (
            &Listing {
                days: days.clone(),
                built_ts: 0,
            },
            &tables,
        ),
        (Some(candles.as_path()), Some(&walked), &feed_lists),
        &Query {
            from: Some(date!(2018 - 03 - 01)),
            to: Some(date!(2018 - 03 - 02)),
            include_untrusted_days: false,
        },
    )
    .unwrap();
    let marked: Vec<&serde_json::Value> = narrowed["underlyings"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| !entry["minute_instruments"].as_array().unwrap().is_empty())
        .collect();
    assert!(
        marked.is_empty(),
        "no chain or stock day in 2018: {marked:?}"
    );
    feed_pool.close().await;
    database.drop(Some(pool)).await;
    drop_role(&role).await;
}
