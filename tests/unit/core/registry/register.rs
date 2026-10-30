use super::*;
use crate::archive::layout::IgnoredReason;
use crate::archive::support::{day_file, named, strikes_of};
use crate::registry::rebuild::rebuild_check;
use crate::registry::support::{
    ARCHIVE_FILES, archive_copy, archive_days, archive_files_except, copy_into, expected,
    fixture_archive, log_file, logged, manifest_day, registered,
};
use crate::registry::writer::RegistryWriter;
use std::fs;
use time::macros::date;

const OCTOBER_29: &str = "archive/INDICES/NIFTY/2026-10-29.bin.zst";
const BANKNIFTY_SEPTEMBER_1: &str = "archive/INDICES/BANKNIFTY/2026-09-01.bin.zst";

#[test]
fn the_manifest_gives_the_ids_the_plan_expects() {
    let want = expected(&archive_days());
    let id = |key: &str| {
        want.keys
            .iter()
            .position(|found| found == key)
            .map(|at| at + 1)
    };
    assert_eq!((want.keys.len(), want.days.len()), (245, 5));
    assert_eq!(id("IDX:NSE:NIFTY"), Some(1));
    assert_eq!(id("IDX:NSE:INDIAVIX"), Some(2));
    assert_eq!(id("OPT:NFO:NIFTY:2026-09-01:2450000:CE"), Some(3));
    assert_eq!(id("OPT:NFO:NIFTY:2026-09-01:2500000:PE"), Some(24));
    assert_eq!(id("OPT:NFO:NIFTY:2026-09-01:2505000:CE"), Some(25));
    assert_eq!(id("OPT:NFO:NIFTY:2026-09-01:2505000:PE"), Some(26));
    assert_eq!(id("IDX:NSE:BANKNIFTY"), Some(27));
    assert_eq!(id("OPT:NFO:BANKNIFTY:2026-09-29:5470000:CE"), Some(28));
    assert_eq!(id("OPT:NFO:BANKNIFTY:2026-09-29:5530000:PE"), Some(41));
    assert_eq!(id("OPT:NFO:NIFTY:2026-09-01:2510000:CE"), Some(42));
    assert_eq!(id("OPT:NFO:NIFTY:2026-09-01:2510000:PE"), Some(43));
    assert_eq!(id("OPT:NFO:NIFTY:2026-11-03:2350000:CE"), Some(44));
    assert_eq!(id("OPT:NFO:NIFTY:2026-11-03:2420000:CE"), Some(72));
    assert_eq!(id("OPT:NFO:NIFTY:2026-11-03:2850000:PE"), Some(245));
    let dates: Vec<&str> = want.days.iter().map(|day| day.date.as_str()).collect();
    assert_eq!(
        dates,
        [
            "2026-08-27",
            "2026-08-31",
            "2026-09-01",
            "2026-09-01",
            "2026-10-29"
        ]
    );
    assert_eq!(want.days[2].source, "INDICES/BANKNIFTY");
}

#[test]
fn the_fixture_archive_registers_the_keys_and_days_the_manifest_derives() {
    let (folder, registration) = registered(&fixture_archive());
    let want = expected(&archive_days());
    let (keys, days) = logged(folder.path());
    assert_eq!(keys, want.keys);
    assert_eq!(days, want.days);
    assert!(registration.indices_found);
    assert_eq!(
        (
            registration.dates,
            registration.source_days,
            registration.new_keys
        ),
        (4, 5, 245)
    );
    assert_eq!(registration.already_registered, 0);
    assert!(registration.refused.is_empty());
    let registered: Vec<(&str, time::Date)> = registration
        .registered
        .iter()
        .map(|day| (day.underlying.name(), day.date))
        .collect();
    assert_eq!(
        registered,
        [
            ("NIFTY", date!(2026 - 08 - 27)),
            ("NIFTY", date!(2026 - 08 - 31)),
            ("BANKNIFTY", date!(2026 - 09 - 01)),
            ("NIFTY", date!(2026 - 09 - 01)),
            ("NIFTY", date!(2026 - 10 - 29)),
        ]
    );
    let ignored: Vec<(&str, IgnoredReason)> = registration
        .ignored
        .iter()
        .map(|entry| (entry.relative.as_str(), entry.reason))
        .collect();
    assert_eq!(
        ignored,
        [(
            "INDICES/NIFTY/.2026-10-29.bin.zst.k3j2.tmp",
            IgnoredReason::Dotfile
        )]
    );
}

#[test]
fn the_same_archive_always_yields_the_same_bytes_after_the_header() {
    let (first, _) = registered(&fixture_archive());
    let (second, _) = registered(&fixture_archive());
    let (first, second) = (log_file(first.path()), log_file(second.path()));
    assert_eq!(first[..8], second[..8]);
    assert_eq!(first[16..], second[16..]);
}

#[test]
fn registering_again_appends_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    register_index_chains(&fixture_archive(), &mut writer).unwrap();
    let before = log_file(folder.path());
    let again = register_index_chains(&fixture_archive(), &mut writer).unwrap();
    assert_eq!((again.source_days, again.already_registered), (0, 5));
    assert!(again.registered.is_empty());
    drop(writer);
    let mut reopened = RegistryWriter::open(folder.path()).unwrap();
    let after_reopening = register_index_chains(&fixture_archive(), &mut reopened).unwrap();
    assert_eq!(
        (
            after_reopening.dates,
            after_reopening.source_days,
            after_reopening.new_keys,
            after_reopening.already_registered
        ),
        (0, 0, 0, 5)
    );
    assert_eq!(log_file(folder.path()), before);
}

#[test]
fn a_new_key_gets_the_next_id_and_no_old_id_moves() {
    let archive = archive_copy(&archive_files_except(OCTOBER_29));
    let (folder, first) = registered(archive.path());
    assert_eq!((first.source_days, first.new_keys), (4, 43));
    let before = log_file(folder.path());
    copy_into(archive.path(), &[OCTOBER_29]);
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    let second = register_index_chains(archive.path(), &mut writer).unwrap();
    assert_eq!(
        (
            second.source_days,
            second.new_keys,
            second.already_registered
        ),
        (1, 202, 4)
    );
    drop(writer);
    let after = log_file(folder.path());
    assert!(after.starts_with(&before));
    let (keys, _) = logged(folder.path());
    assert_eq!(keys.len(), 245);
    assert!(
        keys[43..]
            .iter()
            .all(|key| key.starts_with("OPT:NFO:NIFTY:2026-11-03:"))
    );
    let (whole, _) = registered(&fixture_archive());
    assert_eq!(after[16..], log_file(whole.path())[16..]);
}

#[test]
fn an_older_day_added_later_appends_after_the_existing_ids() {
    let archive = archive_copy(&archive_files_except(BANKNIFTY_SEPTEMBER_1));
    let (folder, first) = registered(archive.path());
    assert_eq!((first.source_days, first.new_keys), (4, 230));
    let (before, _) = logged(folder.path());
    copy_into(archive.path(), &[BANKNIFTY_SEPTEMBER_1]);
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    let second = register_index_chains(archive.path(), &mut writer).unwrap();
    assert_eq!((second.source_days, second.new_keys), (1, 15));
    drop(writer);
    let (keys, days) = logged(folder.path());
    assert_eq!(keys[..230], before[..]);
    assert_eq!(keys[230], "IDX:NSE:BANKNIFTY");
    assert!(
        keys[231..]
            .iter()
            .all(|key| key.starts_with("OPT:NFO:BANKNIFTY:2026-09-29:"))
    );
    assert_eq!(keys.len(), 245);
    let last = days.last().unwrap();
    assert_eq!(
        (last.date.as_str(), last.source.as_str()),
        ("2026-09-01", "INDICES/BANKNIFTY")
    );
    let rebuild = rebuild_check(archive.path(), folder.path());
    assert_eq!(
        (rebuild.difference, rebuild.source_days, rebuild.keys),
        (None, 5, 245)
    );
    let fresh = expected(&archive_days());
    assert_eq!(fresh.keys[26], "IDX:NSE:BANKNIFTY");
}

#[test]
fn a_day_refused_whole_is_reported_and_gets_no_batch() {
    let archive = archive_copy(&ARCHIVE_FILES);
    copy_into(
        archive.path(),
        &[
            "broken/segments_disagree/INDICES/NIFTY/2026-09-02.bin.zst",
            "broken/segments_disagree/INDICES/NIFTY/2026-09-02.p2.bin.zst",
        ],
    );
    let (folder, registration) = registered(archive.path());
    let refused: Vec<(Underlying, time::Date, &str)> = registration
        .refused
        .iter()
        .map(|day| (day.underlying, day.date, day.error.kind()))
        .collect();
    assert_eq!(
        refused,
        [(named("NIFTY"), date!(2026 - 09 - 02), "segments_disagree")]
    );
    assert_eq!((registration.dates, registration.source_days), (4, 5));
    let want = expected(&archive_days());
    let (keys, days) = logged(folder.path());
    assert_eq!(keys, want.keys);
    assert_eq!(days, want.days);
}

#[test]
fn an_unclassified_index_is_reported_and_gets_no_key_and_no_day_record() {
    let archive = archive_copy(&ARCHIVE_FILES);
    let folder = archive.path().join("INDICES/NIFTYNXT50");
    fs::create_dir_all(&folder).unwrap();
    for date in ["2026-08-31", "2026-10-29"] {
        fs::write(folder.join(format!("{date}.bin.zst")), b"").unwrap();
    }
    let (registry, registration) = registered(archive.path());
    let unclassified: Vec<(&str, time::Date)> = registration
        .unclassified
        .iter()
        .map(|day| (day.underlying.name(), day.date))
        .collect();
    assert_eq!(
        unclassified,
        [
            ("NIFTYNXT50", date!(2026 - 08 - 31)),
            ("NIFTYNXT50", date!(2026 - 10 - 29)),
        ]
    );
    assert!(registration.refused.is_empty());
    assert_eq!(
        (
            registration.dates,
            registration.source_days,
            registration.new_keys
        ),
        (4, 5, 245)
    );
    let want = expected(&archive_days());
    let (keys, days) = logged(registry.path());
    assert_eq!(keys, want.keys);
    assert_eq!(days, want.days);
    let rebuild = rebuild_check(archive.path(), registry.path());
    assert_eq!(
        (rebuild.difference, rebuild.source_days, rebuild.keys),
        (None, 5, 245)
    );
}

#[test]
fn a_refused_frame_contributes_no_key() {
    let root = "broken/axis_too_wide";
    let archive = archive_copy(&[]);
    copy_into(
        archive.path(),
        &[&format!("{root}/INDICES/NIFTY/2026-09-02.bin.zst")],
    );
    let (folder, registration) = registered(archive.path());
    let day = manifest_day(root, "NIFTY", "2026-09-02");
    let want = expected(&[day]);
    let (keys, days) = logged(folder.path());
    assert_eq!(keys, want.keys);
    assert_eq!(days, want.days);
    assert_eq!(
        (days[0].frames, days[0].refused, registration.new_keys),
        (9, 1, 12)
    );
    let frames = day_file(day, "INDICES/NIFTY/2026-09-02.bin.zst")["frames"]
        .as_array()
        .unwrap();
    let kept = strikes_of(&frames[0]);
    let refused = frames
        .iter()
        .find(|f| f["expect"] == "axis_too_wide")
        .unwrap();
    let extra: Vec<i64> = strikes_of(refused)
        .into_iter()
        .filter(|strike| !kept.contains(strike))
        .collect();
    assert_eq!(extra.len(), 97);
    for strike in extra {
        assert!(
            !keys.iter().any(|key| key.contains(&format!(":{strike}:"))),
            "{strike}"
        );
    }
}

#[test]
fn the_merge_s_order_not_the_files_assigns_the_ids() {
    let archive = tempfile::tempdir().unwrap();
    let folder = archive.path().join("INDICES/NIFTY");
    fs::create_dir_all(&folder).unwrap();
    let source = fixture_archive().join("INDICES/NIFTY");
    fs::copy(
        source.join("2026-08-31.p2.bin.zst"),
        folder.join("2026-08-31.bin.zst"),
    )
    .unwrap();
    fs::copy(
        source.join("2026-08-31.bin.zst"),
        folder.join("2026-08-31.p2.bin.zst"),
    )
    .unwrap();
    let (registry, _) = registered(archive.path());
    let want = expected(&[manifest_day("archive", "NIFTY", "2026-08-31")]);
    assert_eq!(logged(registry.path()).0, want.keys);
}

#[test]
fn an_archive_without_indices_writes_nothing_beyond_the_header() {
    let empty = tempfile::tempdir().unwrap();
    let (folder, registration) = registered(empty.path());
    assert_eq!(registration, Registration::default());
    assert!(!registration.indices_found);
    assert_eq!(log_file(folder.path()).len(), 16);
}
