use super::*;
use crate::registry::support::three_roots;
use crate::scan::candles::scan_candle_root;
use crate::scan::support::scan_index;
use std::collections::BTreeMap;
use std::fs;
use time::macros::date;

fn stored_with_nothing() -> DayManifest {
    DayManifest {
        ssp_schema: 1,
        date: "2026-10-29".to_string(),
        built_at_ms: 0,
        sources: BTreeMap::new(),
        extra: BTreeMap::new(),
    }
}

#[test]
fn a_candle_record_on_a_stored_day_is_never_looked_for_in_the_archive() {
    let candles = tempfile::tempdir().unwrap();
    let ohlc = crate::candles::support::ohlc();
    let mut scans = ScanIndex::default();
    let mut seen = 0;
    scan_candle_root(&ohlc, |record| {
        seen += 1;
        scans.insert(&record);
    });
    assert!(seen > 0);
    let day = date!(2026 - 10 - 29);
    let no_archive = candles.path().join("no-archive");
    let late = late_source(&stored_with_nothing(), day, &no_archive, &scans);
    assert!(matches!(late, Ok(None)), "{late:?}");
    let archive_sources = scan_index(three_roots().path());
    let late = late_source(&stored_with_nothing(), day, &no_archive, &archive_sources);
    assert!(matches!(late, Err(ManifestError::Io(_))), "{late:?}");
}

#[test]
fn the_index_lives_in_v2() {
    use crate::store::budget::tests::publish;
    use crate::store::layout::VERSION_FOLDER;
    use crate::store::manifest::tests::{LIMIT, ok};
    use crate::store::publication::Expected;
    let (cache, scratch) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let day = date!(2026 - 10 - 29);
    publish(scratch.path(), day, "first", 1, Expected::Absent);
    fs::rename(scratch.path().join(VERSION_FOLDER), cache.path().join("v1")).unwrap();
    let old_index = fs::read(cache.path().join("v1/manifest.json")).unwrap();
    assert!(String::from_utf8_lossy(&old_index).contains("2026-10-29"));
    assert!(ok(ok(Catalog::open(cache.path(), LIMIT)).days()).is_empty());
    let generation = publish(cache.path(), day, "second", 2, Expected::Absent);
    let days = ok(ok(Catalog::open(cache.path(), LIMIT)).days());
    assert_eq!(days.len(), 1);
    assert_eq!(days[0].generation, generation);
    let index = fs::read(cache.path().join("v2/manifest.json")).unwrap();
    assert!(String::from_utf8_lossy(&index).contains(&generation));
    assert_eq!(
        fs::read(cache.path().join("v1/manifest.json")).unwrap(),
        old_index
    );
}
