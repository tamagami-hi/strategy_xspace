use crate::db::{TestDatabase, drop_role};
use sqlx::PgPool;
use sqlx::postgres::PgConnectOptions;
use ssp_app::catalogue::{Catalogues, Sources};
use ssp_app::config::Secret;
use ssp_app::db::feed_role::{FeedLogin, ensure};
use ssp_core::catalogue::build::Query;
use ssp_core::feed::Feed;
use ssp_core::registry::log::read_log;
use ssp_feed::refresh::{Listing, catalogue, listing_of, tables_of};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::OffsetDateTime;
use uuid::Uuid;

const PASSWORD: &str = "the feed's password in a test";

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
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
    let tables = tables_of(&feed_pool).await.unwrap();
    assert!(!tables.sessions.is_empty());
    assert!(!tables.lot_sizes.is_empty());
    assert!(!tables.charges.is_empty());
    let archive = fixtures().join("archive");
    let registry_folder = tempfile::tempdir().unwrap();
    std::fs::copy(
        fixtures().join("registry/registry.v1.matrix.log"),
        registry_folder.path().join("registry.v1.log"),
    )
    .unwrap();
    let log = std::fs::read(registry_folder.path().join("registry.v1.log")).unwrap();
    let feed = Feed {
        archive: archive.clone(),
        store: None,
        registry: Arc::new(read_log(&log).registry),
    };
    let Listing { days, .. } = listing_of(&archive, 0).unwrap();
    let catalogues = Catalogues::default();
    let sources = Sources {
        archive: archive.clone(),
        registry: registry_folder.path().to_path_buf(),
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
        let answered = catalogue(&feed, &listing, &tables, &query).unwrap();
        assert_eq!(answered, serde_json::to_value(&from_app).unwrap());
    }
    feed_pool.close().await;
    database.drop(Some(pool)).await;
    drop_role(&role).await;
}
