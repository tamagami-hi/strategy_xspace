use crate::db::TestDatabase;
use crate::market_scan::fixtures;
use ssp_app::catalogue::{Catalogues, Sources};
use ssp_core::registry::log::{LOG_FILE, read_log};
use std::fs;
use std::path::Path;
use std::sync::Arc;
use time::OffsetDateTime;

const GOLDEN: &str = "registry.v1.log";
const LATER: &str = "registry.v1.sensex.log";

fn sources_over(folder: &Path, golden: &str) -> Sources {
    fs::copy(
        fixtures().join("registry").join(golden),
        folder.join(LOG_FILE),
    )
    .unwrap();
    Sources {
        archive: fixtures().join("archive"),
        registry: folder.to_path_buf(),
        candles: None,
    }
}

fn ids_in(golden: &str) -> u32 {
    let bytes = fs::read(fixtures().join("registry").join(golden)).unwrap();
    read_log(&bytes).registry.assigned()
}

#[tokio::test]
async fn every_reader_of_the_catalogue_shares_the_one_registry_it_read() {
    let (database, pool) = TestDatabase::migrated().await;
    let folder = tempfile::tempdir().unwrap();
    let sources = sources_over(folder.path(), GOLDEN);
    let catalogues = Catalogues::default();
    let now = OffsetDateTime::now_utc();
    catalogues.rebuild(&pool, &sources, now).await.unwrap();
    let run = catalogues.registry().unwrap();
    let replay = catalogues.registry().unwrap();
    assert_eq!(run.assigned(), ids_in(GOLDEN));
    assert!(
        Arc::ptr_eq(&run, &replay),
        "a second reader was handed a registry of its own"
    );
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_reader_keeps_the_registry_it_took_while_a_rebuild_answers_the_new_one() {
    let (database, pool) = TestDatabase::migrated().await;
    let folder = tempfile::tempdir().unwrap();
    let catalogues = Catalogues::default();
    let now = OffsetDateTime::now_utc();
    let first = sources_over(folder.path(), GOLDEN);
    catalogues.rebuild(&pool, &first, now).await.unwrap();
    let running = catalogues.registry().unwrap();
    let later = sources_over(folder.path(), LATER);
    catalogues.rebuild(&pool, &later, now).await.unwrap();
    let opened = catalogues.registry().unwrap();
    assert_ne!(ids_in(GOLDEN), ids_in(LATER));
    assert_eq!(running.assigned(), ids_in(GOLDEN));
    assert_eq!(opened.assigned(), ids_in(LATER));
    assert!(!Arc::ptr_eq(&running, &opened));
    database.drop(Some(pool)).await;
}
