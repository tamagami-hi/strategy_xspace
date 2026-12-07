use super::*;
use crate::archive::support::{fixtures, named};
use crate::exchange::Exchange;
use crate::registry::handmade::{call, day_record, index};
use crate::registry::key::Key;
use crate::registry::log::{LOG_FILE, Tail, read_log};
use crate::registry::record::{AttributeRecord, Batch, KeyRecord};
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
            withdrawn: 0,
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
    changed_key[0].keys[2].key = call("NIFTY", 2_450_001);
    let mut changed_spot = batches.clone();
    changed_spot[2].keys[0].key = Key::IndexSpot(index("FINNIFTY"));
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
fn every_other_field_of_a_batch_is_compared_with_the_archive() {
    let batches = fixture_batches();
    let mut fewer_keys = batches.clone();
    let last = fewer_keys.last_mut().unwrap();
    let dropped = last.keys.pop().unwrap();
    last.day.ids.retain(|id| *id != dropped.id);
    let mut with_attribute = batches.clone();
    with_attribute[0].attributes.push(AttributeRecord {
        id: 1,
        name: "kite_token".to_string(),
        value: "256265".to_string(),
        first_date: Some(date!(2026 - 08 - 27)),
        last_date: Some(date!(2026 - 08 - 27)),
    });
    let mut changed_expiry = batches.clone();
    changed_expiry[1].day.expiry_date = Some(date!(2026 - 09 - 08));
    let mut changed_duplicates = batches.clone();
    changed_duplicates[2].day.duplicates += 1;
    let mut changed_refused = batches.clone();
    changed_refused[0].day.refused += 1;
    let mut changed_trust = batches.clone();
    changed_trust[4].day.axis_untrusted = true;
    let cases = [
        (
            fewer_keys,
            date!(2026 - 10 - 29),
            "INDICES/NIFTY",
            "number of new keys",
        ),
        (
            with_attribute,
            date!(2026 - 08 - 27),
            "INDICES/NIFTY",
            "attributes",
        ),
        (
            changed_expiry,
            date!(2026 - 08 - 31),
            "INDICES/NIFTY",
            "expiry_date",
        ),
        (
            changed_duplicates,
            date!(2026 - 09 - 01),
            "INDICES/BANKNIFTY",
            "duplicates",
        ),
        (
            changed_refused,
            date!(2026 - 08 - 27),
            "INDICES/NIFTY",
            "refused",
        ),
        (
            changed_trust,
            date!(2026 - 10 - 29),
            "INDICES/NIFTY",
            "axis_untrusted",
        ),
    ];
    for (changed, date, source, field) in cases {
        let folder = written(&changed);
        let rebuild = rebuild_check(&fixture_archive(), folder.path());
        assert!(
            !rebuild.reproduced(),
            "{field}: the changed log was reproduced"
        );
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
fn a_day_the_archive_now_refuses_or_a_source_it_holds_no_folder_for_is_reported() {
    let (folder, _) = registered(&fixtures().join("broken/axis_too_wide"));
    let rebuild = rebuild_check(&fixtures().join("broken/zstd_truncated"), folder.path());
    assert_eq!((rebuild.source_days, rebuild.keys), (0, 0));
    let difference = rebuild.difference.unwrap();
    assert_eq!(
        (difference.date, difference.source.as_deref()),
        (Some(date!(2026 - 09 - 02)), Some("INDICES/NIFTY"))
    );
    assert!(
        difference.detail.contains("the archive refuses the day"),
        "{}",
        difference.detail
    );
    for (source, detail) in [
        ("STOCKS", "the archive has no STOCKS file for 2026-08-27"),
        ("INDICES_HIS", "INDICES_HIS is not a source of the archive"),
    ] {
        let mut batches = fixture_batches();
        batches[0].day.source = source.to_string();
        let folder = written(&batches);
        let difference = rebuild_check(&fixture_archive(), folder.path())
            .difference
            .unwrap();
        assert_eq!(
            (difference.date, difference.source.as_deref()),
            (Some(date!(2026 - 08 - 27)), Some(source))
        );
        assert!(difference.detail.contains(detail), "{}", difference.detail);
    }
}

#[test]
fn a_batch_of_an_index_this_release_has_no_row_for_reads_but_is_not_derived_again() {
    let mut batches = fixture_batches();
    let later = Index {
        underlying: named("NIFTYNXT50"),
        exchange: Exchange::Nse,
    };
    batches.push(Batch {
        keys: vec![KeyRecord {
            id: 246,
            key: Key::IndexSpot(later),
        }],
        attributes: Vec::new(),
        day: day_record(date!(2026 - 10 - 29), "INDICES/NIFTYNXT50", &[2, 246]),
    });
    let folder = written(&batches);
    let read = read_log(&log_file(folder.path()));
    assert_eq!(read.tail, Tail::Clean);
    assert_eq!(
        read.registry.key(246).map(Key::spelling).as_deref(),
        Some("IDX:NSE:NIFTYNXT50")
    );
    let rebuild = rebuild_check(&fixture_archive(), folder.path());
    assert_eq!((rebuild.source_days, rebuild.keys), (5, 245));
    let difference = rebuild.difference.unwrap();
    assert_eq!(
        (difference.date, difference.source.as_deref()),
        (Some(date!(2026 - 10 - 29)), Some("INDICES/NIFTYNXT50"))
    );
    assert!(
        difference
            .detail
            .contains("no exchange is classified for NIFTYNXT50"),
        "{}",
        difference.detail
    );
}

#[test]
fn a_log_ending_in_an_unfinished_batch_is_not_reproduced_and_says_why() {
    let batches = fixture_batches();
    let folder = written(&batches[..4]);
    let path = folder.path().join(LOG_FILE);
    let mut bytes = fs::read(&path).unwrap();
    let committed = bytes.len();
    batches[4].keys[0].encode_into(&mut bytes);
    fs::write(&path, &bytes).unwrap();
    let rebuild = rebuild_check(&fixture_archive(), folder.path());
    assert_eq!((rebuild.source_days, rebuild.keys), (4, 43));
    assert!(
        !rebuild.reproduced(),
        "a log ending mid-batch was reproduced"
    );
    let difference = rebuild.difference.unwrap();
    assert_eq!((difference.date, difference.source), (None, None));
    let detail = difference.detail;
    assert!(detail.contains("unfinished batch"), "{detail}");
    assert!(detail.contains(&format!("offset {committed}")), "{detail}");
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
