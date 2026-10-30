use super::*;
use crate::archive::layout::Underlying;
use crate::registry::handmade::call;
use crate::registry::key::Key;
use crate::registry::log::{LOG_FILE, read_log};
use crate::registry::record::Batch;
use crate::registry::support::{
    archive_copy, archive_files_except, fixture_archive, log_file, registered,
};
use crate::registry::writer::RegistryWriter;
use std::fs;
use time::macros::date;

fn fixture_batches() -> Vec<Batch> {
    let (folder, _) = registered(&fixture_archive());
    read_log(&log_file(folder.path())).batches
}

fn written(batches: &[Batch]) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    for batch in batches {
        writer.append(std::slice::from_ref(batch)).unwrap();
    }
    folder
}

#[test]
fn a_fresh_fixture_registry_is_reproduced() {
    let (folder, _) = registered(&fixture_archive());
    let rebuild = rebuild_check(&fixture_archive(), folder.path());
    assert_eq!(
        rebuild,
        Rebuild {
            source_days: 5,
            keys: 245,
            difference: None
        }
    );
    assert!(rebuild.reproduced());
}

#[test]
fn a_registered_day_the_archive_no_longer_has_is_reported() {
    let (folder, _) = registered(&fixture_archive());
    let archive = archive_copy(&archive_files_except(
        "archive/INDICES/NIFTY/2026-10-29.bin.zst",
    ));
    let rebuild = rebuild_check(archive.path(), folder.path());
    assert!(!rebuild.reproduced());
    assert_eq!((rebuild.source_days, rebuild.keys), (4, 43));
    let difference = rebuild.difference.unwrap();
    assert_eq!(difference.date, Some(date!(2026 - 10 - 29)));
    assert_eq!(difference.source.as_deref(), Some("INDICES/NIFTY"));
    assert!(
        difference.detail.contains("no INDICES/NIFTY file"),
        "{}",
        difference.detail
    );
}

#[test]
fn a_batch_the_archive_does_not_give_is_reported_at_its_day() {
    let batches = fixture_batches();
    let mut changed_key = batches.clone();
    changed_key[0].keys[2].key = call(Underlying::Nifty, 2_450_001);
    let mut changed_spot = batches.clone();
    changed_spot[2].keys[0].key = Key::IndexSpot(Underlying::Finnifty);
    let mut changed_frames = batches.clone();
    changed_frames[2].day.frames += 1;
    let mut changed_rate = batches.clone();
    let rate = &mut changed_rate[3].day.segments[0].tickvault_rate;
    *rate = f64::from_bits(rate.to_bits() + 1);
    let mut changed_ids = batches.clone();
    changed_ids[4].day.ids.retain(|id| *id != 1);
    let cases = [
        (changed_key, date!(2026 - 08 - 27), "INDICES/NIFTY", "key 3"),
        (
            changed_spot,
            date!(2026 - 09 - 01),
            "INDICES/BANKNIFTY",
            "key 27",
        ),
        (
            changed_frames,
            date!(2026 - 09 - 01),
            "INDICES/BANKNIFTY",
            "frames",
        ),
        (
            changed_rate,
            date!(2026 - 09 - 01),
            "INDICES/NIFTY",
            "segments",
        ),
        (changed_ids, date!(2026 - 10 - 29), "INDICES/NIFTY", "ids"),
    ];
    for (changed, date, source, field) in cases {
        let folder = written(&changed);
        let rebuild = rebuild_check(&fixture_archive(), folder.path());
        let difference = rebuild.difference.unwrap();
        assert_eq!(
            (difference.date, difference.source.as_deref()),
            (Some(date), Some(source)),
            "{field}"
        );
        assert!(difference.detail.contains(field), "{}", difference.detail);
    }
}

#[test]
fn a_torn_a_refused_or_a_missing_log_is_not_reproduced_and_says_why() {
    let bytes = log_file(registered(&fixture_archive()).0.path());
    let torn = tempfile::tempdir().unwrap();
    fs::write(torn.path().join(LOG_FILE), &bytes[..bytes.len() - 3]).unwrap();
    let rebuild = rebuild_check(&fixture_archive(), torn.path());
    assert_eq!((rebuild.source_days, rebuild.keys), (4, 43));
    let difference = rebuild.difference.unwrap();
    assert_eq!((difference.date, difference.source), (None, None));
    assert!(difference.detail.contains("torn"), "{}", difference.detail);
    let refused = tempfile::tempdir().unwrap();
    let mut flipped = bytes.clone();
    *flipped.last_mut().unwrap() ^= 0x01;
    fs::write(refused.path().join(LOG_FILE), &flipped).unwrap();
    let detail = rebuild_check(&fixture_archive(), refused.path())
        .difference
        .unwrap()
        .detail;
    assert!(detail.contains("refused at offset"), "{detail}");
    let missing = tempfile::tempdir().unwrap();
    let detail = rebuild_check(&fixture_archive(), missing.path())
        .difference
        .unwrap()
        .detail;
    assert!(detail.contains("could not be read"), "{detail}");
}
