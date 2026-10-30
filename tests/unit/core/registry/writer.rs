use super::*;
use crate::archive::layout::Underlying;
use crate::registry::bytes::{HEADER_LEN, header, read_header};
use crate::registry::error::BadRecord;
use crate::registry::handmade::{batch, call, day_ends, framed, log_bytes, three_batches, walk};
use crate::registry::key::Key;
use crate::registry::log::{LOG_FILE, Tail, read_log};
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};
use tempfile::TempDir;
use time::macros::date;

fn now_ms() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    u64::try_from(since.as_millis()).unwrap()
}

fn folder_with(bytes: &[u8]) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(LOG_FILE), bytes).unwrap();
    folder
}

fn log_of(folder: &TempDir) -> Vec<u8> {
    fs::read(folder.path().join(LOG_FILE)).unwrap()
}

#[test]
fn a_new_folder_gets_its_lock_and_a_header_with_the_creation_time() {
    let folder = tempfile::tempdir().unwrap();
    let before = now_ms();
    let writer = RegistryWriter::open(folder.path()).unwrap();
    let after = now_ms();
    assert!(folder.path().join(LOCK_FILE).is_file());
    let bytes = log_of(&folder);
    assert_eq!(bytes.len(), HEADER_LEN);
    let created = read_header(&bytes).unwrap();
    assert!(
        before <= created && created <= after,
        "{before} {created} {after}"
    );
    assert_eq!(
        writer.opened(),
        Opened {
            created: true,
            created_unix_ms: created,
            truncated_bytes: 0
        }
    );
    assert_eq!(writer.registry().assigned(), 0);
    assert_eq!(writer.log_path(), folder.path().join(LOG_FILE));
}

#[test]
fn a_folder_that_does_not_exist_is_refused_and_not_created() {
    let parent = tempfile::tempdir().unwrap();
    let missing = parent.path().join("registry");
    let error = RegistryWriter::open(&missing).unwrap_err();
    assert_eq!(error.kind(), "no_folder");
    assert!(error.to_string().contains("does not exist"), "{error}");
    assert!(!missing.exists());
}

#[test]
fn appended_batches_are_read_back_by_the_next_writer() {
    let folder = tempfile::tempdir().unwrap();
    let batches = three_batches();
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    for one in batches.chunks(1) {
        writer.append(one).unwrap();
    }
    assert_eq!(writer.registry().assigned(), 7);
    let created = writer.opened().created_unix_ms;
    drop(writer);
    let mut expected = header(created).to_vec();
    for batch in &batches {
        batch.encode_into(&mut expected);
    }
    assert_eq!(log_of(&folder), expected);
    let reopened = RegistryWriter::open(folder.path()).unwrap();
    assert_eq!(
        reopened.opened(),
        Opened {
            created: false,
            created_unix_ms: created,
            truncated_bytes: 0
        }
    );
    assert_eq!(reopened.registry().assigned(), 7);
    assert_eq!(
        reopened.registry().id(&call(Underlying::Nifty, 2_420_000)),
        Some(7)
    );
    let read = read_log(&log_of(&folder));
    assert_eq!(read.batches, batches);
    assert_eq!(read.tail, Tail::Clean);
}

#[test]
fn a_second_writer_finds_the_registry_locked_until_the_first_is_dropped() {
    let folder = tempfile::tempdir().unwrap();
    let first = RegistryWriter::open(folder.path()).unwrap();
    let error = RegistryWriter::open(folder.path()).unwrap_err();
    assert_eq!(error.kind(), "locked");
    assert!(error.to_string().contains("registry.lock"), "{error}");
    drop(first);
    assert!(RegistryWriter::open(folder.path()).is_ok());
}

#[test]
fn a_torn_tail_goes_with_its_unfinished_batch_and_nothing_else() {
    let batches = three_batches();
    let bytes = log_bytes(&batches);
    let last = walk(&bytes).last().unwrap().offset;
    let keep = day_ends(&bytes)[1];
    for cut in [last + 2, last + 30, bytes.len() - 2] {
        let folder = folder_with(&bytes[..cut]);
        let writer = RegistryWriter::open(folder.path()).unwrap();
        assert_eq!(
            writer.opened().truncated_bytes,
            (cut - keep) as u64,
            "{cut}"
        );
        assert!(!writer.opened().created, "{cut}");
        assert_eq!(writer.registry().assigned(), 6, "{cut}");
        drop(writer);
        assert_eq!(log_of(&folder), bytes[..keep], "{cut}");
    }
}

#[test]
fn an_unfinished_batch_is_truncated_on_open() {
    let batches = three_batches();
    let mut bytes = log_bytes(&batches[..2]);
    let keep = bytes.len();
    batches[2].keys[0].encode_into(&mut bytes);
    let folder = folder_with(&bytes);
    let writer = RegistryWriter::open(folder.path()).unwrap();
    assert_eq!(writer.opened().truncated_bytes, (bytes.len() - keep) as u64);
    assert_eq!(writer.registry().id(&batches[2].keys[0].key), None);
    drop(writer);
    assert_eq!(log_of(&folder), bytes[..keep]);
}

#[test]
fn a_file_shorter_than_its_header_is_written_again() {
    let folder = folder_with(&header(5)[..10]);
    let writer = RegistryWriter::open(folder.path()).unwrap();
    assert!(writer.opened().created);
    assert_eq!(writer.opened().truncated_bytes, 10);
    let bytes = log_of(&folder);
    assert_eq!(bytes.len(), HEADER_LEN);
    assert_eq!(read_header(&bytes), Ok(writer.opened().created_unix_ms));
}

#[test]
fn a_bad_record_anywhere_refuses_the_registry_and_leaves_the_file_unchanged() {
    let bytes = log_bytes(&three_batches());
    let records = walk(&bytes);
    let middle = records[5].offset;
    let last = records.last().unwrap().offset;
    let mut cases = Vec::new();
    let mut payload = bytes.clone();
    payload[middle + 9] ^= 0x01;
    cases.push((payload, middle, "crc"));
    let mut last_crc = bytes.clone();
    *last_crc.last_mut().unwrap() ^= 0x80;
    cases.push((last_crc, last, "crc"));
    for length in [0u32, 1_048_577] {
        let mut out = bytes.clone();
        out[middle..middle + 4].copy_from_slice(&length.to_le_bytes());
        cases.push((out, middle, "length"));
    }
    let mut kind_9 = bytes[..middle].to_vec();
    kind_9.extend_from_slice(&framed(&[9, 1, 2, 3]));
    kind_9.extend_from_slice(&bytes[middle..]);
    cases.push((kind_9, middle, "unknown_kind"));
    let mut magic = bytes.clone();
    magic[0] = b'X';
    cases.push((magic, 0, "magic"));
    let mut version = bytes.clone();
    version[6] = 2;
    cases.push((version, 0, "format_version"));
    for (bad, offset, kind) in cases {
        let folder = folder_with(&bad);
        let error = RegistryWriter::open(folder.path()).unwrap_err();
        match &error {
            RegistryError::Refused {
                offset: at, error, ..
            } => assert_eq!((*at, error.kind()), (offset as u64, kind)),
            other => panic!("{other:?}"),
        }
        assert!(
            error.to_string().contains(&format!("offset {offset}")),
            "{error}"
        );
        assert_eq!(log_of(&folder), bad, "{kind} at {offset}");
    }
}

#[test]
fn append_refuses_batches_that_break_the_order_and_writes_none_of_them() {
    let folder = tempfile::tempdir().unwrap();
    let batches = three_batches();
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    writer.append(&batches[..1]).unwrap();
    let before = log_of(&folder);
    let gap = batch(
        date!(2026 - 09 - 01),
        "INDICES/NIFTY",
        &[(9, call(Underlying::Nifty, 2_455_000))],
        &[1, 9],
    );
    let error = writer.append(&[batches[1].clone(), gap]).unwrap_err();
    assert_eq!(
        error,
        RegistryError::Batch(BadRecord::IdOutOfOrder { id: 9, expected: 7 })
    );
    let repeated = writer.append(&batches[..1]).unwrap_err();
    assert_eq!(repeated.kind(), "batch");
    assert_eq!(log_of(&folder), before);
    assert_eq!(writer.registry().assigned(), 4);
    assert_eq!(
        writer.registry().id(&Key::IndexSpot(Underlying::Banknifty)),
        None
    );
    writer.append(&batches[1..2]).unwrap();
    assert_eq!(writer.registry().assigned(), 6);
    assert_eq!(read_log(&log_of(&folder)).batches, batches[..2]);
}

#[test]
fn an_empty_append_writes_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    writer.append(&[]).unwrap();
    assert_eq!(log_of(&folder).len(), HEADER_LEN);
}
