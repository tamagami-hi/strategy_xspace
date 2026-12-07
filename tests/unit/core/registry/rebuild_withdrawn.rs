use super::*;
use crate::registry::log::read_log;
use crate::registry::support::{
    archive_copy, archive_files_except, fixture_archive, log_file, registered,
};
use crate::registry::withdrawn::{Selection, WITHDRAWN_FILE, withdraw};
use crate::registry::writer::RegistryWriter;
use std::fs;
use time::macros::date;

const LAST: &str = "archive/INDICES/NIFTY/2026-10-29.bin.zst";
const FIRST: &str = "archive/INDICES/NIFTY/2026-08-27.bin.zst";

fn list(folder: &Path, date: Date, source: &str) {
    let one = Selection {
        from: date,
        to: date,
        source: Some(source.to_string()),
        reason: "moved aside".to_string(),
    };
    withdraw(folder, &one).unwrap();
}

#[test]
fn a_listed_source_day_the_archive_no_longer_has_is_taken_as_withdrawn() {
    let (folder, _) = registered(&fixture_archive());
    let archive = archive_copy(&archive_files_except(LAST));
    let unlisted = rebuild_check(archive.path(), folder.path());
    let difference = unlisted.difference.unwrap();
    assert_eq!(difference.source.as_deref(), Some("INDICES/NIFTY"));
    assert!(
        difference
            .detail
            .contains("no INDICES/NIFTY file for 2026-10-29"),
        "{}",
        difference.detail
    );
    list(folder.path(), date!(2026 - 10 - 29), "INDICES/NIFTY");
    let rebuild = rebuild_check(archive.path(), folder.path());
    assert_eq!(
        rebuild,
        Rebuild {
            source_days: 4,
            keys: 43,
            withdrawn: 1,
            difference: None
        }
    );
}

#[test]
fn the_batches_after_a_withdrawn_one_are_still_checked_against_its_ids() {
    let (folder, _) = registered(&fixture_archive());
    let batches = read_log(&log_file(folder.path())).batches;
    list(folder.path(), date!(2026 - 08 - 27), "INDICES/NIFTY");
    let archive = archive_copy(&archive_files_except(FIRST));
    let rebuild = rebuild_check(archive.path(), folder.path());
    assert!(rebuild.reproduced(), "{:?}", rebuild.difference);
    assert_eq!((rebuild.source_days, rebuild.withdrawn), (4, 1));
    assert_eq!(rebuild.keys, 245 - batches[0].keys.len() as u64);
    let changed = tempfile::tempdir().unwrap();
    let mut writer = RegistryWriter::open(changed.path()).unwrap();
    let mut later = batches.clone();
    later[3].day.frames += 1;
    writer.append(&later).unwrap();
    drop(writer);
    let reason = fs::read(folder.path().join(WITHDRAWN_FILE)).unwrap();
    fs::write(changed.path().join(WITHDRAWN_FILE), reason).unwrap();
    let rebuild = rebuild_check(archive.path(), changed.path());
    let difference = rebuild.difference.unwrap();
    assert_eq!(
        (difference.date, difference.source.as_deref()),
        (Some(date!(2026 - 09 - 01)), Some("INDICES/NIFTY"))
    );
    assert!(
        difference.detail.contains("frames"),
        "{}",
        difference.detail
    );
}

#[test]
fn a_missing_source_day_that_is_not_listed_still_fails_and_is_named() {
    let (folder, _) = registered(&fixture_archive());
    list(folder.path(), date!(2026 - 08 - 27), "INDICES/NIFTY");
    let archive = archive_copy(&archive_files_except(LAST));
    let rebuild = rebuild_check(archive.path(), folder.path());
    assert_eq!((rebuild.source_days, rebuild.withdrawn), (3, 1));
    let difference = rebuild.difference.unwrap();
    assert_eq!(
        (difference.date, difference.source.as_deref()),
        (Some(date!(2026 - 10 - 29)), Some("INDICES/NIFTY"))
    );
    assert!(
        difference
            .detail
            .contains("no INDICES/NIFTY file for 2026-10-29"),
        "{}",
        difference.detail
    );
}

#[test]
fn a_list_that_does_not_parse_stops_the_check_and_names_the_file() {
    let (folder, _) = registered(&fixture_archive());
    fs::write(folder.path().join(WITHDRAWN_FILE), "{").unwrap();
    let rebuild = rebuild_check(&fixture_archive(), folder.path());
    assert_eq!((rebuild.source_days, rebuild.withdrawn), (0, 0));
    let difference = rebuild.difference.unwrap();
    assert_eq!((difference.date, difference.source), (None, None));
    assert!(
        difference.detail.contains(WITHDRAWN_FILE),
        "{}",
        difference.detail
    );
    assert!(
        difference.detail.contains("does not parse"),
        "{}",
        difference.detail
    );
}
