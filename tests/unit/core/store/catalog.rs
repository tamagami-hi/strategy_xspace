use super::*;
use crate::archive::support::fixtures;
use crate::registry::log::read_log;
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

fn registry_of(golden: &str) -> Registry {
    read_log(&fs::read(fixtures().join("registry").join(golden)).unwrap()).registry
}

#[test]
fn a_candle_source_on_a_stored_day_is_never_looked_for_in_the_archive() {
    let candles = tempfile::tempdir().unwrap();
    let folder = tempfile::tempdir().unwrap();
    let mut writer = crate::registry::writer::RegistryWriter::open(folder.path()).unwrap();
    let ohlc = crate::candles::support::ohlc();
    crate::registry::candles::register_candles(&ohlc, &mut writer).unwrap();
    let registry = writer.registry().clone();
    let day = date!(2026 - 10 - 29);
    assert!(registry.sources_on(day).count() > 0);
    let no_archive = candles.path().join("no-archive");
    let late = late_source(&stored_with_nothing(), day, &no_archive, &registry);
    assert!(matches!(late, Ok(None)), "{late:?}");
    let archive_sources = registry_of("registry.v1.matrix.log");
    let late = late_source(&stored_with_nothing(), day, &no_archive, &archive_sources);
    assert!(matches!(late, Err(ManifestError::Io(_))), "{late:?}");
}
