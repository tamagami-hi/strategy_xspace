use super::{list_archive, scan_chain};
use crate::archive::layout::Underlying;
use crate::archive::layout::chain_day_files;
use crate::archive::support::{
    ARCHIVE_FILES, archive_copy, fixture_archive, fixtures, three_roots,
};
use crate::scan::support::{FrozenRecord, frozen_keys, frozen_records, records};
use crate::scan::{ScanKind, ScanRecord, ScanState};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use time::macros::date;

type Fields = (
    Option<u32>,
    Option<u64>,
    Option<u64>,
    Option<u64>,
    Option<bool>,
);

fn fields_of(record: &ScanRecord) -> Fields {
    (
        record.schema_version,
        record.frames,
        record.duplicates,
        record.refused_frames,
        record.axis_untrusted,
    )
}

fn frozen_fields(day: &FrozenRecord) -> Fields {
    (
        Some(day.schema_version),
        Some(day.frames),
        Some(day.duplicates),
        Some(day.refused_frames),
        Some(day.axis_untrusted),
    )
}

fn by_source_day(found: Vec<ScanRecord>) -> BTreeMap<(String, String), ScanRecord> {
    let keyed = found.into_iter().map(|record| {
        let at = (record.date.to_string(), record.source.clone());
        (at, record)
    });
    keyed.collect()
}

fn assert_records_equal_the_frozen(archive: &Path, name: &str) {
    let days = frozen_records(name);
    let found = by_source_day(records(archive));
    assert_eq!(found.len(), days.len(), "{name}");
    for day in days {
        let record = &found[&(day.date.to_string(), day.source.clone())];
        assert_eq!(record.state, ScanState::Accepted, "{record:?}");
        assert_eq!(record.reason, None);
        assert_eq!(
            fields_of(record),
            frozen_fields(&day),
            "{} {}",
            day.source,
            day.date
        );
    }
}

#[test]
fn each_source_day_s_record_equals_its_kept_day_record() {
    assert_records_equal_the_frozen(&fixture_archive(), "archive");
    let sensex = fixtures().join("sensex");
    let days = frozen_records("sensex");
    let found = by_source_day(records(&sensex));
    let day = days
        .iter()
        .find(|day| day.source == "INDICES/SENSEX")
        .unwrap();
    let record = &found[&(day.date.to_string(), day.source.clone())];
    assert_eq!(fields_of(record), frozen_fields(day));
    let roots = three_roots();
    assert_records_equal_the_frozen(roots.path(), "three_roots");
}

#[test]
fn a_matrix_day_holds_the_kept_keys_with_their_tokens_and_lots() {
    let roots = three_roots();
    let days = frozen_records("three_roots");
    let found = by_source_day(records(roots.path()));
    let mut matrices = 0;
    for day in days
        .iter()
        .filter(|day| !day.source.starts_with("INDICES/"))
    {
        matrices += 1;
        let record = &found[&(day.date.to_string(), day.source.clone())];
        assert_eq!(record.kind, ScanKind::ArchiveMatrix);
        let want: BTreeMap<String, (Option<u64>, Option<u32>)> = frozen_keys()
            .into_iter()
            .filter(|held| held.source == day.source && held.date == day.date)
            .map(|held| (held.key, (held.kite_token, held.lot)))
            .collect();
        let held: BTreeMap<String, (Option<u64>, Option<u32>)> = record
            .holdings
            .as_ref()
            .unwrap()
            .iter()
            .map(|holding| (holding.key.to_string(), (holding.kite_token, holding.lot)))
            .collect();
        assert_eq!(held, want, "{}", day.source);
        let stock_futures = want.keys().any(|key| key.starts_with("SFUT:NFO:"));
        assert_eq!(stock_futures, day.source == "STOCKS");
    }
    assert_eq!(matrices, 2);
}

#[test]
fn a_cut_day_is_refused_naming_its_error_and_an_unclassified_index_is_not_decoded() {
    let archive = archive_copy(&ARCHIVE_FILES);
    let file = archive.path().join("INDICES/NIFTY/2026-09-01.bin.zst");
    let bytes = fs::read(&file).unwrap();
    fs::write(&file, &bytes[..bytes.len() / 2]).unwrap();
    let folder = archive.path().join("INDICES/NIFTYNXT50");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("2026-10-29.bin.zst"), b"").unwrap();
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let files = chain_day_files(archive.path(), nifty, date!(2026 - 09 - 01))
        .unwrap()
        .unwrap();
    let cut = scan_chain(&files);
    assert_eq!(cut.state, ScanState::Refused);
    let reason = cut.reason.clone().unwrap();
    assert!(reason.contains("2026-09-01"), "{reason}");
    assert_eq!(fields_of(&cut), (None, None, None, None, None));
    let found = by_source_day(records(archive.path()));
    let left = &found[&("2026-10-29".to_string(), "INDICES/NIFTYNXT50".to_string())];
    assert_eq!(left.state, ScanState::LeftOut);
    assert_eq!(left.reason.as_deref(), Some("unclassified"));
    let refused = &found[&("2026-09-01".to_string(), "INDICES/NIFTY".to_string())];
    assert_eq!(refused, &cut);
    let accepted = found.values().filter(|r| r.state == ScanState::Accepted);
    assert_eq!(accepted.count(), 4);
}

fn matrix_names(case: &str, kind: &str) -> ScanRecord {
    let archive = tempfile::tempdir().unwrap();
    fs::create_dir_all(archive.path().join("INDICES")).unwrap();
    let target = archive.path().join(kind);
    fs::create_dir_all(&target).unwrap();
    let source = fixtures().join("matrix_names").join(case).join(kind);
    fs::copy(
        source.join("2026-10-29.bin.zst"),
        target.join("2026-10-29.bin.zst"),
    )
    .unwrap();
    let listing = list_archive(archive.path()).unwrap();
    let mut found: Vec<ScanRecord> = listing
        .by_date
        .values()
        .flatten()
        .map(|s| s.scan())
        .collect();
    assert_eq!(found.len(), 1);
    found.remove(0)
}

#[test]
fn a_matrix_row_no_key_holds_is_refused_and_an_unclassified_index_is_left_out() {
    let colon = matrix_names("colon", "STOCKS");
    assert_eq!(colon.state, ScanState::Refused);
    let reason = colon.reason.unwrap();
    assert!(reason.contains("key_malformed"), "{reason}");
    assert!(reason.contains("STOCKS/2026-10-29.bin.zst"), "{reason}");
    assert_eq!(colon.holdings, None);
    let unclassified = matrix_names("unclassified", "INDICES_FnO");
    assert_eq!(unclassified.state, ScanState::LeftOut);
    assert_eq!(
        unclassified.reason.as_deref(),
        Some("unclassified: NIFTYNXT50")
    );
}
