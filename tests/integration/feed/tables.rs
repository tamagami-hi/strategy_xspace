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
    let registry_folder = tempfile::tempdir().unwrap();
    let sources = Sources {
        archive: archive.clone(),
        registry: registry_folder.path().to_path_buf(),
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
