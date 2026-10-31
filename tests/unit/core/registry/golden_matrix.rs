use crate::archive::support::fixtures;
use crate::registry::attributes::{KITE_TOKEN, LOT_SIZE};
use crate::registry::error::RegistryError;
use crate::registry::handmade::walk;
use crate::registry::log::{LOG_FILE, Tail, read_log};
use crate::registry::rebuild::rebuild_check;
use crate::registry::register::register_archive;
use crate::registry::support::{
    as_expected, expected_with, log_file, registered, three_roots, three_roots_days,
};
use crate::registry::writer::RegistryWriter;
use std::fs;
use tempfile::TempDir;

const SENSEX_BYTES: usize = 30_352;
const INDEX_FNO_RECORDS: usize = 28;

fn golden() -> Vec<u8> {
    fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap()
}

fn sensex_golden() -> Vec<u8> {
    fs::read(fixtures().join("registry/registry.v1.sensex.log")).unwrap()
}

fn folder_with(bytes: &[u8]) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(LOG_FILE), bytes).unwrap();
    folder
}

#[test]
fn the_third_golden_reads_as_the_manifest_says_for_the_three_roots() {
    let bytes = golden();
    let read = read_log(&bytes);
    assert_eq!(read.tail, Tail::Clean);
    assert_eq!(read.committed, bytes.len() as u64);
    let (chains, matrices) = three_roots_days();
    let want = expected_with(&chains, &matrices);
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
    assert_eq!((read.batches.len(), read.registry.assigned()), (8, 281));
    assert_eq!(
        (read.records.key, read.records.day, read.records.attribute),
        (281, 8, 45)
    );
    let id = |key: &str| keys.iter().position(|found| found == key).map(|at| at + 1);
    assert_eq!(id("FUT:NFO:NIFTY:2026-11-24"), Some(261));
    assert_eq!(id("EQ:NSE:M&M"), Some(269));
    assert_eq!(id("FUT:NFO:ABB:2026-11-24"), Some(281));
    let registry = &read.registry;
    assert_eq!(registry.attribute(269, KITE_TOKEN), Some("519937"));
    assert_eq!(registry.attribute(281, LOT_SIZE), Some("125"));
    assert_eq!(registry.attribute(246, KITE_TOKEN), Some("265"));
}

#[test]
fn its_first_30352_bytes_are_the_sensex_golden_header_included() {
    let sensex = sensex_golden();
    assert_eq!(sensex.len(), SENSEX_BYTES);
    let bytes = golden();
    assert_eq!(bytes[..SENSEX_BYTES], sensex[..]);
    assert_eq!(bytes.len(), 36_325);
}

#[test]
fn appending_to_the_sensex_golden_or_registering_from_scratch_reproduces_it() {
    let bytes = golden();
    let archive = three_roots();
    let copy = folder_with(&sensex_golden());
    let mut writer = RegistryWriter::open(copy.path()).unwrap();
    let appended = register_archive(archive.path(), &mut writer).unwrap();
    drop(writer);
    assert_eq!(
        (
            appended.source_days,
            appended.new_keys,
            appended.already_registered
        ),
        (2, 21, 6)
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
        (None, 8, 281)
    );
}

#[test]
fn a_torn_record_in_a_matrix_batch_goes_back_to_its_batch_and_registers_again() {
    let bytes = golden();
    let records: Vec<_> = walk(&bytes)
        .into_iter()
        .filter(|record| record.offset >= SENSEX_BYTES)
        .collect();
    assert_eq!(records.len(), 68);
    let index_fno_end = records[INDEX_FNO_RECORDS - 1].end;
    assert_eq!(records[INDEX_FNO_RECORDS - 1].kind, 2);
    let archive = three_roots();
    for (cut, kept, again) in [
        (records[3].offset + 6, SENSEX_BYTES, (2, 21)),
        (
            records[INDEX_FNO_RECORDS - 1].offset + 9,
            SENSEX_BYTES,
            (2, 21),
        ),
        (records[40].offset + 2, index_fno_end, (1, 13)),
        (bytes.len() - 1, index_fno_end, (1, 13)),
    ] {
        let folder = folder_with(&bytes[..cut]);
        let mut writer = RegistryWriter::open(folder.path()).unwrap();
        assert_eq!(
            writer.opened().truncated_bytes,
            (cut - kept) as u64,
            "{cut}"
        );
        assert_eq!(log_file(folder.path()), bytes[..kept], "{cut}");
        let registered = register_archive(archive.path(), &mut writer).unwrap();
        assert_eq!(
            (registered.source_days, registered.new_keys),
            again,
            "{cut}"
        );
        drop(writer);
        assert_eq!(log_file(folder.path()), bytes, "{cut}");
    }
}

#[test]
fn a_bad_crc_in_a_matrix_batch_is_refused_at_its_offset_and_the_file_left_unchanged() {
    let bytes = golden();
    let records: Vec<_> = walk(&bytes)
        .into_iter()
        .filter(|record| record.offset >= SENSEX_BYTES)
        .collect();
    let first = records[0].offset;
    let mut flipped = bytes.clone();
    flipped[first + 9] ^= 0x10;
    let last = records[67].offset;
    let mut last_crc = bytes.clone();
    *last_crc.last_mut().unwrap() ^= 0x02;
    for (bad, offset, batches) in [(flipped, first, 6), (last_crc, last, 7)] {
        let read = read_log(&bad);
        let refused = match &read.tail {
            Tail::Refused { offset: at, error } => Some((*at, error.kind())),
            _ => None,
        };
        assert_eq!(refused, Some((offset as u64, "crc")));
        assert_eq!(read.batches.len(), batches);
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
