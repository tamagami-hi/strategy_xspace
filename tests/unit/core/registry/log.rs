use super::*;
use crate::archive::layout::Underlying;
use crate::registry::bytes::{HEADER_LEN, header};
use crate::registry::error::BadRecord;
use crate::registry::handmade::{
    CREATED_UNIX_MS, call, day_ends, framed, log_bytes, three_batches, walk,
};
use crate::registry::key::Key;

fn refusal(read: &LogRead) -> (u64, &'static str) {
    match &read.tail {
        Tail::Refused { offset, error } => (*offset, error.kind()),
        other => panic!("not refused: {other:?}"),
    }
}

fn spliced(bytes: &[u8], at: usize, record: &[u8]) -> Vec<u8> {
    let mut out = bytes[..at].to_vec();
    out.extend_from_slice(record);
    out.extend_from_slice(&bytes[at..]);
    out
}

#[test]
fn a_log_gives_back_its_batches_in_file_order() {
    let batches = three_batches();
    let bytes = log_bytes(&batches);
    let read = read_log(&bytes);
    assert_eq!(read.created_unix_ms, Some(CREATED_UNIX_MS));
    assert_eq!(read.batches, batches);
    assert_eq!(read.tail, Tail::Clean);
    assert_eq!(read.length, bytes.len() as u64);
    assert_eq!(read.committed, bytes.len() as u64);
    assert_eq!(
        read.records,
        RecordCounts {
            key: 7,
            day: 3,
            attribute: 0
        }
    );
    assert_eq!(read.registry.assigned(), 7);
    assert_eq!(read.registry.id(&Key::IndiaVix), Some(2));
}

#[test]
fn a_log_of_its_header_alone_is_clean_and_empty() {
    let read = read_log(&header(CREATED_UNIX_MS));
    assert_eq!(read.created_unix_ms, Some(CREATED_UNIX_MS));
    assert_eq!(read.committed, HEADER_LEN as u64);
    assert_eq!(read.tail, Tail::Clean);
    assert!(read.batches.is_empty());
}

#[test]
fn a_file_shorter_than_its_header_holds_no_record() {
    for length in [0, 1, 15] {
        let read = read_log(&header(CREATED_UNIX_MS)[..length]);
        assert_eq!(read.created_unix_ms, None, "{length}");
        assert_eq!(read.committed, 0, "{length}");
        assert_eq!(read.length, length as u64, "{length}");
        assert_eq!(read.tail, Tail::Torn { offset: 0 }, "{length}");
        assert!(read.batches.is_empty(), "{length}");
    }
}

#[test]
fn a_record_the_file_ends_inside_of_is_a_torn_tail() {
    let batches = three_batches();
    let bytes = log_bytes(&batches);
    let last = walk(&bytes).last().unwrap().offset;
    let second_day_end = day_ends(&bytes)[1];
    for cut in [last + 2, last + 30, bytes.len() - 2] {
        let read = read_log(&bytes[..cut]);
        assert_eq!(read.batches, batches[..2], "{cut}");
        assert_eq!(
            read.tail,
            Tail::Torn {
                offset: last as u64
            },
            "{cut}"
        );
        assert_eq!(read.committed, second_day_end as u64, "{cut}");
        assert_eq!(read.registry.assigned(), 6, "{cut}");
        assert_eq!(read.registry.id(&call(Underlying::Nifty, 2_420_000)), None);
        assert_eq!(read.records.key, 6, "{cut}");
    }
}

#[test]
fn complete_records_after_the_last_day_record_are_an_unfinished_batch() {
    let batches = three_batches();
    let mut bytes = log_bytes(&batches[..2]);
    let committed = bytes.len();
    batches[2].keys[0].encode_into(&mut bytes);
    let read = read_log(&bytes);
    assert_eq!(read.batches, batches[..2]);
    assert_eq!(
        read.tail,
        Tail::Unfinished {
            offset: committed as u64,
            records: 1
        }
    );
    assert_eq!(read.committed, committed as u64);
    assert_eq!(read.registry.assigned(), 6);
    assert_eq!(read.registry.id(&batches[2].keys[0].key), None);
}

#[test]
fn a_bad_record_in_the_middle_stops_the_reader_there() {
    let batches = three_batches();
    let bytes = log_bytes(&batches);
    let middle = walk(&bytes)[5].offset;
    let mut flipped = bytes.clone();
    flipped[middle + 9] ^= 0x01;
    let read = read_log(&flipped);
    assert_eq!(refusal(&read), (middle as u64, "crc"));
    assert_eq!(read.batches, batches[..1]);
    assert_eq!(read.committed, day_ends(&bytes)[0] as u64);
    assert_eq!(read.registry.assigned(), 4);
    assert_eq!(
        read.registry.id(&Key::IndexSpot(Underlying::Banknifty)),
        None
    );
}

#[test]
fn a_bad_crc_in_the_last_record_is_refused_never_taken_for_a_torn_tail() {
    let batches = three_batches();
    let mut bytes = log_bytes(&batches);
    let last = walk(&bytes).last().unwrap().offset;
    *bytes.last_mut().unwrap() ^= 0x80;
    let read = read_log(&bytes);
    assert_eq!(refusal(&read), (last as u64, "crc"));
    assert_eq!(read.batches, batches[..2]);
}

#[test]
fn every_kind_of_bad_record_is_refused_where_it_is() {
    let bytes = log_bytes(&three_batches());
    let middle = walk(&bytes)[5].offset;
    let with_length = |length: u32| {
        let mut out = bytes.clone();
        out[middle..middle + 4].copy_from_slice(&length.to_le_bytes());
        out
    };
    let mut magic = bytes.clone();
    magic[0] = b'X';
    let mut version = bytes.clone();
    version[6] = 2;
    let misspelled = {
        let mut body = vec![1u8];
        body.extend_from_slice(&5u32.to_le_bytes());
        for text in ["IDX:NSE:NIFTY", "NSE", "BANKNIFTY", ""] {
            body.extend_from_slice(&(text.len() as u64).to_le_bytes());
            body.extend_from_slice(text.as_bytes());
        }
        body.extend_from_slice(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);
        framed(&body)
    };
    let cases = [
        (with_length(0), middle, "length"),
        (with_length(1_048_577), middle, "length"),
        (
            spliced(&bytes, middle, &framed(&[9, 1, 2, 3])),
            middle,
            "unknown_kind",
        ),
        (spliced(&bytes, middle, &misspelled), middle, "spelling"),
        (magic, 0, "magic"),
        (version, 0, "format_version"),
    ];
    for (bad, offset, kind) in cases {
        let read = read_log(&bad);
        assert_eq!(refusal(&read), (offset as u64, kind), "{kind}");
        assert_eq!(read.batches.len(), usize::from(offset > 0), "{kind}");
    }
}

#[test]
fn a_record_that_breaks_the_order_is_refused_at_its_offset() {
    let mut batches = three_batches();
    batches[1].keys[0].id = 6;
    let bytes = log_bytes(&batches);
    let read = read_log(&bytes);
    assert_eq!(
        read.tail,
        Tail::Refused {
            offset: walk(&bytes)[5].offset as u64,
            error: BadRecord::IdOutOfOrder { id: 6, expected: 5 }
        }
    );
    assert_eq!(read.batches, batches[..1]);
}
