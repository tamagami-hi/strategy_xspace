use crate::archive::chain::columns::Side;
use crate::archive::layout::Underlying;
use crate::archive::support::fixtures;
use crate::registry::error::RegistryError;
use crate::registry::handmade::{nifty_spot_record, walk};
use crate::registry::key::Key;
use crate::registry::log::{LOG_FILE, Tail, read_log};
use crate::registry::rebuild::rebuild_check;
use crate::registry::register::register_index_chains;
use crate::registry::support::{
    archive_days, as_expected, expected, fixture_archive, log_file, registered,
};
use crate::registry::writer::RegistryWriter;
use std::fs;
use tempfile::TempDir;
use time::macros::date;

fn golden() -> Vec<u8> {
    fs::read(fixtures().join("registry").join(LOG_FILE)).unwrap()
}

fn folder_with(bytes: &[u8]) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(LOG_FILE), bytes).unwrap();
    folder
}

fn day_records(bytes: &[u8]) -> Vec<(usize, usize)> {
    walk(bytes)
        .into_iter()
        .filter(|record| record.kind == 2)
        .map(|record| (record.offset, record.end))
        .collect()
}

fn holds(bytes: &[u8], text: &str) -> bool {
    bytes
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

#[test]
fn the_golden_log_reads_as_the_manifest_says() {
    let bytes = golden();
    let read = read_log(&bytes);
    assert_eq!(read.tail, Tail::Clean);
    assert_eq!(read.committed, bytes.len() as u64);
    assert_eq!(bytes[..8], [0x53, 0x53, 0x50, 0x52, 0x45, 0x47, 0x01, 0x00]);
    let first = nifty_spot_record();
    assert_eq!(bytes[16..16 + first.len()], first[..]);
    let want = expected(&archive_days());
    let keys: Vec<String> = read
        .registry
        .keys()
        .map(|(_, key)| key.spelling())
        .collect();
    assert_eq!(keys, want.keys);
    let days: Vec<_> = read
        .batches
        .iter()
        .map(|batch| as_expected(&batch.day))
        .collect();
    assert_eq!(days, want.days);
    let option = Key::IndexOption {
        underlying: Underlying::Nifty,
        expiry: date!(2026 - 11 - 03),
        strike_paise: 2_420_000,
        side: Side::Call,
    };
    let ids = [
        read.registry.id(&Key::IndexSpot(Underlying::Nifty)),
        read.registry.id(&Key::IndiaVix),
        read.registry.id(&option),
    ];
    assert_eq!(ids, [Some(1), Some(2), Some(72)]);
    assert_eq!(option.spelling(), "OPT:NFO:NIFTY:2026-11-03:2420000:CE");
}

#[test]
fn a_rebuild_reproduces_every_byte_but_the_creation_time() {
    let bytes = golden();
    let (folder, _) = registered(&fixture_archive());
    let rebuilt = log_file(folder.path());
    assert_eq!(rebuilt.len(), bytes.len());
    assert_eq!(rebuilt[..8], bytes[..8]);
    assert_eq!(rebuilt[16..], bytes[16..]);
    let copy = folder_with(&bytes);
    let rebuild = rebuild_check(&fixture_archive(), copy.path());
    assert_eq!(
        (rebuild.difference, rebuild.source_days, rebuild.keys),
        (None, 5, 245)
    );
}

#[test]
fn a_torn_last_record_is_truncated_with_its_batch_and_registered_again() {
    let bytes = golden();
    let days = day_records(&bytes);
    assert_eq!(days.len(), 5);
    let (last, end) = days[4];
    assert_eq!(end, bytes.len());
    let fourth_end = days[3].1;
    for cut in [bytes.len() - 3, last + 2] {
        let torn = &bytes[..cut];
        let read = read_log(torn);
        assert_eq!(read.batches.len(), 4, "{cut}");
        assert_eq!(
            read.tail,
            Tail::Torn {
                offset: last as u64
            },
            "{cut}"
        );
        assert_eq!(read.registry.assigned(), 43, "{cut}");
        let folder = folder_with(torn);
        let mut writer = RegistryWriter::open(folder.path()).unwrap();
        assert_eq!(
            writer.opened().truncated_bytes,
            (cut - fourth_end) as u64,
            "{cut}"
        );
        assert_eq!(log_file(folder.path()), bytes[..fourth_end], "{cut}");
        let again = register_index_chains(&fixture_archive(), &mut writer).unwrap();
        assert_eq!((again.source_days, again.new_keys), (1, 202), "{cut}");
        drop(writer);
        assert_eq!(log_file(folder.path()), bytes, "{cut}");
    }
}

#[test]
fn a_bad_crc_is_refused_where_it_is_and_the_file_left_unchanged() {
    let bytes = golden();
    let days = day_records(&bytes);
    let (banknifty, banknifty_end) = days[2];
    assert!(holds(&bytes[banknifty..banknifty_end], "INDICES/BANKNIFTY"));
    assert!(holds(&bytes[banknifty..banknifty_end], "2026-09-01"));
    let mut flipped = bytes.clone();
    flipped[banknifty + 20] ^= 0x04;
    let mut last_crc = bytes.clone();
    *last_crc.last_mut().unwrap() ^= 0x40;
    for (bad, offset, served) in [(flipped, banknifty, 2), (last_crc, days[4].0, 4)] {
        let read = read_log(&bad);
        match &read.tail {
            Tail::Refused { offset: at, error } => {
                assert_eq!((*at, error.kind()), (offset as u64, "crc"));
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(read.batches.len(), served);
        let folder = folder_with(&bad);
        match RegistryWriter::open(folder.path()).unwrap_err() {
            RegistryError::Refused { offset: at, .. } => assert_eq!(at, offset as u64),
            other => panic!("{other:?}"),
        }
        assert_eq!(log_file(folder.path()), bad);
    }
}
