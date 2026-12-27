use super::*;
use crate::archive::source;
use crate::archive::support::{files, fixtures, read_failed};
use std::io::{self, ErrorKind, Read};

fn record(payload: &[u8]) -> Vec<u8> {
    let mut out = (payload.len() as u32).to_le_bytes().to_vec();
    out.extend_from_slice(payload);
    out
}

#[derive(Debug, PartialEq, Eq)]
enum Seen {
    Record(u64, Vec<u8>),
    Torn(TornTail),
}

fn walk<R: Read>(reader: R) -> io::Result<(Vec<Seen>, u64)> {
    let mut framer = Framer::new(reader);
    let mut seen = Vec::new();
    loop {
        match framer.next_step()? {
            Step::Record(record) => seen.push(Seen::Record(record.offset, record.payload.to_vec())),
            Step::Torn(tail) => {
                seen.push(Seen::Torn(tail));
                break;
            }
            Step::End => break,
        }
    }
    Ok((seen, framer.consumed()))
}

struct Trickle<'a> {
    bytes: &'a [u8],
    interrupt_first: bool,
}

impl Read for Trickle<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.interrupt_first {
            self.interrupt_first = false;
            return Err(io::Error::from(ErrorKind::Interrupted));
        }
        let Some((first, rest)) = self.bytes.split_first() else {
            return Ok(0);
        };
        if buf.is_empty() {
            return Ok(0);
        }
        buf[0] = *first;
        self.bytes = rest;
        Ok(1)
    }
}

struct FailsAfter {
    bytes: Vec<u8>,
    kind: ErrorKind,
}

impl Read for FailsAfter {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.bytes.is_empty() {
            return Err(io::Error::new(self.kind, "incomplete frame"));
        }
        let n = buf.len().min(self.bytes.len());
        buf[..n].copy_from_slice(&self.bytes[..n]);
        self.bytes.drain(..n);
        Ok(n)
    }
}

#[test]
fn records_come_with_their_offsets_and_payloads() {
    let bytes = [record(b"abc"), record(b""), record(b"xy")].concat();
    let (seen, consumed) = walk(bytes.as_slice()).unwrap();
    assert_eq!(
        seen,
        [
            Seen::Record(0, b"abc".to_vec()),
            Seen::Record(7, Vec::new()),
            Seen::Record(11, b"xy".to_vec()),
        ]
    );
    assert_eq!(consumed, bytes.len() as u64);
}

#[test]
fn records_read_a_byte_at_a_time_are_the_same_records() {
    let bytes = [record(b"abc"), record(b"defgh")].concat();
    let trickle = Trickle {
        bytes: &bytes,
        interrupt_first: true,
    };
    let (seen, consumed) = walk(trickle).unwrap();
    assert_eq!(
        seen,
        [
            Seen::Record(0, b"abc".to_vec()),
            Seen::Record(7, b"defgh".to_vec())
        ]
    );
    assert_eq!(consumed, 16);
}

#[test]
fn an_empty_stream_has_no_records() {
    let (seen, consumed) = walk([].as_slice()).unwrap();
    assert!(seen.is_empty());
    assert_eq!(consumed, 0);
}

#[test]
fn one_to_three_trailing_bytes_are_a_torn_tail_with_no_declared_length() {
    for extra in 1..=3u64 {
        let mut bytes = record(b"abc");
        bytes.extend(std::iter::repeat_n(9u8, extra as usize));
        let (seen, consumed) = walk(bytes.as_slice()).unwrap();
        assert_eq!(
            seen,
            [
                Seen::Record(0, b"abc".to_vec()),
                Seen::Torn(TornTail {
                    offset: 7,
                    declared_len: None,
                    available: extra
                }),
            ]
        );
        assert_eq!(consumed, 7 + extra);
    }
}

#[test]
fn a_payload_shorter_than_its_length_is_a_torn_tail_never_padded() {
    let mut bytes = record(b"ab");
    bytes.extend_from_slice(&10u32.to_le_bytes());
    bytes.extend_from_slice(b"abcd");
    let (seen, consumed) = walk(bytes.as_slice()).unwrap();
    assert_eq!(
        seen,
        [
            Seen::Record(0, b"ab".to_vec()),
            Seen::Torn(TornTail {
                offset: 6,
                declared_len: Some(10),
                available: 8
            }),
        ]
    );
    assert_eq!(consumed, 14);
}

#[test]
fn a_read_that_fails_mid_payload_is_a_read_failure_not_a_torn_tail() {
    let mut bytes = 10u32.to_le_bytes().to_vec();
    bytes.extend_from_slice(b"abcd");
    for kind in [ErrorKind::UnexpectedEof, ErrorKind::Other] {
        let reader = FailsAfter {
            bytes: bytes.clone(),
            kind,
        };
        assert_eq!(walk(reader).unwrap_err().kind(), kind);
    }
    let prefix_only = FailsAfter {
        bytes: vec![1, 0],
        kind: ErrorKind::UnexpectedEof,
    };
    assert_eq!(
        walk(prefix_only).unwrap_err().kind(),
        ErrorKind::UnexpectedEof
    );
}

#[test]
fn a_zstd_stream_cut_short_is_a_read_failure_never_a_torn_tail() {
    let path = fixtures().join("broken/zstd_truncated/INDICES/NIFTY/2026-09-02.bin.zst");
    let opened = source::open(&path).unwrap();
    assert_eq!(
        walk(opened.reader).unwrap_err().kind(),
        ErrorKind::UnexpectedEof
    );
}

#[test]
fn each_fixture_file_has_the_manifest_records_and_torn_tail() {
    for entry in files().iter().filter(|f| !read_failed(f)) {
        let path = fixtures().join(entry["path"].as_str().unwrap());
        let (seen, consumed) = walk(source::open(&path).unwrap().reader).unwrap();
        let records = seen
            .iter()
            .filter(|s| matches!(s, Seen::Record(..)))
            .count();
        assert_eq!(
            records as u64,
            entry["records"].as_u64().unwrap(),
            "{path:?}"
        );
        assert_eq!(consumed, entry["raw_bytes"].as_u64().unwrap());
        let torn = seen.iter().find_map(|s| match s {
            Seen::Torn(tail) => Some(*tail),
            Seen::Record(..) => None,
        });
        let expected = &entry["torn_tail"];
        match torn {
            None => assert!(expected.is_null(), "{path:?}"),
            Some(tail) => {
                assert_eq!(tail.offset, expected["offset"].as_u64().unwrap());
                assert_eq!(
                    tail.declared_len.map(u64::from),
                    expected["declared_len"].as_u64()
                );
                assert_eq!(tail.available, expected["available"].as_u64().unwrap());
            }
        }
    }
}

#[test]
fn a_record_longer_than_the_longest_is_not_read_at_all() {
    let bytes = [record(&[7; 9]), record(&[8; 10])].concat();
    let mut reader = bytes.as_slice();
    let mut framer = Framer::of_records_up_to(9, &mut reader);
    assert!(matches!(framer.next_step(), Ok(Step::Record(_))));
    let torn = TornTail {
        offset: 13,
        declared_len: Some(10),
        available: 4,
    };
    assert_eq!(framer.next_step().unwrap(), Step::Torn(torn));
    assert_eq!(reader.len(), 10);
}
