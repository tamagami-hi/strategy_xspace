use crate::archive::chain::columns::Side;
use crate::archive::support::fixtures;
use crate::registry::error::RegistryError;
use crate::registry::handmade::{index, walk};
use crate::registry::key::Key;
use crate::registry::log::{LOG_FILE, Tail, read_log};
use crate::registry::rebuild::rebuild_check;
use crate::registry::register::register_index_chains;
use crate::registry::support::{
    ARCHIVE_FILES, archive_copy, archive_days, as_expected, expected, log_file, manifest_day,
    registered,
};
use crate::registry::writer::RegistryWriter;
use std::fs;
use tempfile::TempDir;
use time::macros::date;

const SENSEX_FILE: &str = "sensex/INDICES/SENSEX/2026-10-29.bin.zst";
const A2_BYTES: usize = 28_516;

fn golden() -> Vec<u8> {
    fs::read(fixtures().join("registry/registry.v1.sensex.log")).unwrap()
}

fn first_golden() -> Vec<u8> {
    fs::read(fixtures().join("registry").join(LOG_FILE)).unwrap()
}

fn both_roots() -> TempDir {
    let mut files = ARCHIVE_FILES.to_vec();
    files.push(SENSEX_FILE);
    archive_copy(&files)
}

fn folder_with(bytes: &[u8]) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(LOG_FILE), bytes).unwrap();
    folder
}

fn sensex_option(strike_paise: i64, side: Side) -> Key {
    Key::IndexOption {
        index: index("SENSEX"),
        expiry: date!(2026 - 10 - 29),
        strike_paise,
        side,
    }
}

#[test]
fn the_second_golden_reads_as_the_manifest_says_for_both_roots() {
    let bytes = golden();
    let read = read_log(&bytes);
    assert_eq!(read.tail, Tail::Clean);
    assert_eq!(read.committed, bytes.len() as u64);
    let mut days = archive_days();
    days.push(manifest_day("sensex", "SENSEX", "2026-10-29"));
    let want = expected(&days);
    let keys: Vec<String> = read
        .registry
        .keys()
        .map(|(_, key)| key.spelling())
        .collect();
    assert_eq!(keys, want.keys);
    let logged: Vec<_> = read
        .batches
        .iter()
        .map(|batch| as_expected(&batch.day))
        .collect();
    assert_eq!(logged, want.days);
    assert_eq!((read.batches.len(), read.registry.assigned()), (6, 260));
    let ids = [
        read.registry.id(&Key::IndiaVix),
        read.registry.id(&Key::IndexSpot(index("SENSEX"))),
        read.registry.id(&sensex_option(8_170_000, Side::Call)),
        read.registry.id(&sensex_option(8_200_000, Side::Call)),
        read.registry.id(&sensex_option(8_200_000, Side::Put)),
        read.registry.id(&sensex_option(8_230_000, Side::Put)),
    ];
    assert_eq!(
        ids,
        [
            Some(2),
            Some(246),
            Some(247),
            Some(253),
            Some(254),
            Some(260)
        ]
    );
    assert_eq!(
        sensex_option(8_200_000, Side::Put).spelling(),
        "OPT:BFO:SENSEX:2026-10-29:8200000:PE"
    );
    assert_eq!(Key::IndexSpot(index("SENSEX")).spelling(), "IDX:BSE:SENSEX");
}

#[test]
fn its_first_28516_bytes_are_a2_s_golden_header_included() {
    let first = first_golden();
    assert_eq!(first.len(), A2_BYTES);
    let bytes = golden();
    assert_eq!(bytes[..A2_BYTES], first[..]);
    assert_eq!(bytes.len(), 30_352);
}

#[test]
fn appending_to_a2_s_golden_or_registering_from_scratch_reproduces_it() {
    let bytes = golden();
    let archive = both_roots();
    let copy = folder_with(&first_golden());
    let mut writer = RegistryWriter::open(copy.path()).unwrap();
    let appended = register_index_chains(archive.path(), &mut writer).unwrap();
    drop(writer);
    assert_eq!(
        (
            appended.source_days,
            appended.new_keys,
            appended.already_registered
        ),
        (1, 15, 5)
    );
    assert_eq!(log_file(copy.path()), bytes);
    let (fresh, _) = registered(archive.path());
    let fresh = log_file(fresh.path());
    assert_eq!(fresh.len(), bytes.len());
    assert_eq!(fresh[..8], bytes[..8]);
    assert_eq!(fresh[16..], bytes[16..]);
    let rebuild = rebuild_check(archive.path(), folder_with(&bytes).path());
    assert_eq!(
        (rebuild.difference, rebuild.source_days, rebuild.keys),
        (None, 6, 260)
    );
}

#[test]
fn a_torn_record_in_the_sensex_batch_goes_back_to_a2_s_golden_and_registers_again() {
    let bytes = golden();
    let records: Vec<_> = walk(&bytes)
        .into_iter()
        .filter(|record| record.offset >= A2_BYTES)
        .collect();
    assert_eq!(records.len(), 16);
    assert_eq!(records[0].offset, A2_BYTES);
    let archive = both_roots();
    for cut in [
        records[3].offset + 6,
        records[15].offset + 2,
        bytes.len() - 1,
    ] {
        let folder = folder_with(&bytes[..cut]);
        let mut writer = RegistryWriter::open(folder.path()).unwrap();
        assert_eq!(
            writer.opened().truncated_bytes,
            (cut - A2_BYTES) as u64,
            "{cut}"
        );
        assert_eq!(log_file(folder.path()), first_golden(), "{cut}");
        let again = register_index_chains(archive.path(), &mut writer).unwrap();
        assert_eq!((again.source_days, again.new_keys), (1, 15), "{cut}");
        drop(writer);
        assert_eq!(log_file(folder.path()), bytes, "{cut}");
    }
}

#[test]
fn a_bad_crc_in_the_sensex_batch_is_refused_at_its_offset_and_the_file_left_unchanged() {
    let bytes = golden();
    let records: Vec<_> = walk(&bytes)
        .into_iter()
        .filter(|record| record.offset >= A2_BYTES)
        .collect();
    let spot = records[0].offset;
    let mut flipped = bytes.clone();
    flipped[spot + 9] ^= 0x10;
    let day = records[15].offset;
    let mut last_crc = bytes.clone();
    *last_crc.last_mut().unwrap() ^= 0x02;
    for (bad, offset) in [(flipped, spot), (last_crc, day)] {
        let read = read_log(&bad);
        let refused = match &read.tail {
            Tail::Refused { offset: at, error } => Some((*at, error.kind())),
            _ => None,
        };
        assert_eq!(refused, Some((offset as u64, "crc")));
        assert_eq!(read.batches.len(), 5);
        let folder = folder_with(&bad);
        let opened = RegistryWriter::open(folder.path()).map(|_| ());
        let at = match opened {
            Err(RegistryError::Refused { offset: at, .. }) => Some(at),
            _ => None,
        };
        assert_eq!(at, Some(offset as u64));
        assert_eq!(log_file(folder.path()), bad);
    }
}
