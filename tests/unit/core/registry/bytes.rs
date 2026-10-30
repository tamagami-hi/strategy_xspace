use super::*;
use crate::registry::handmade::{bitwise_crc32c, framed, nifty_spot_body, nifty_spot_record};

#[test]
fn the_independent_crc32c_gives_the_check_value_and_agrees_with_the_crate() {
    assert_eq!(bitwise_crc32c(b"123456789"), 0xE306_9283);
    assert_eq!(crc32c::crc32c(b"123456789"), 0xE306_9283);
    let body = nifty_spot_body();
    assert_eq!(crc32c::crc32c(&body), bitwise_crc32c(&body));
    assert_eq!(
        crc32c::crc32c_append(crc32c::crc32c(&body[..1]), &body[1..]),
        bitwise_crc32c(&body)
    );
}

#[test]
fn the_header_is_the_magic_the_format_version_and_the_creation_time() {
    let written = header(0x0102_0304_0506_0708);
    assert_eq!(written.len(), HEADER_LEN);
    assert_eq!(written.len(), 16);
    assert_eq!(
        written,
        [
            0x53, 0x53, 0x50, 0x52, 0x45, 0x47, 0x01, 0x00, 0x08, 0x07, 0x06, 0x05, 0x04, 0x03,
            0x02, 0x01
        ]
    );
    assert_eq!(read_header(&written), Ok(0x0102_0304_0506_0708));
    let mut wrong_magic = written;
    wrong_magic[5] = b'H';
    assert_eq!(read_header(&wrong_magic), Err(BadRecord::Magic));
    let mut version_2 = written;
    version_2[6] = 2;
    assert_eq!(read_header(&version_2), Err(BadRecord::FormatVersion(2)));
}

#[test]
fn a_record_is_its_length_its_kind_its_payload_and_the_crc_of_both() {
    let mut out = vec![9u8];
    push_record(&mut out, 1, |payload| {
        payload
            .u32(1)
            .string("IDX:NSE:NIFTY")
            .string("NSE")
            .string("NIFTY")
            .string("")
            .i64(0)
            .u8(0)
            .u8(1);
    });
    assert_eq!(out[0], 9);
    assert_eq!(&out[1..], nifty_spot_record().as_slice());
    let mut day = Vec::new();
    push_record(&mut day, 2, |payload| {
        payload.u64(7).f64(0.052603).u32s(&[1, 2]);
    });
    let mut body = vec![2u8];
    body.extend_from_slice(&7u64.to_le_bytes());
    body.extend_from_slice(&0.052603f64.to_le_bytes());
    body.extend_from_slice(&2u64.to_le_bytes());
    body.extend_from_slice(&1u32.to_le_bytes());
    body.extend_from_slice(&2u32.to_le_bytes());
    assert_eq!(day, framed(&body));
}

#[test]
fn a_complete_record_is_framed_from_its_offset() {
    let record = nifty_spot_record();
    let mut bytes = header(5).to_vec();
    bytes.extend_from_slice(&record);
    bytes.extend_from_slice(&record);
    let first = frame_at(&bytes, HEADER_LEN);
    assert_eq!(
        first,
        Framed::Record {
            kind: 1,
            payload: &record[5..72],
            next: HEADER_LEN + 76,
        }
    );
    assert!(matches!(
        frame_at(&bytes, HEADER_LEN + 76),
        Framed::Record { kind: 1, next, .. } if next == bytes.len()
    ));
    assert_eq!(frame_at(&bytes, bytes.len()), Framed::End);
}

#[test]
fn a_record_the_bytes_end_inside_of_is_torn() {
    let record = nifty_spot_record();
    for cut in [1, 3, 4, 5, 40, 71, 72, 75] {
        assert_eq!(frame_at(&record[..cut], 0), Framed::Torn, "{cut}");
    }
}

#[test]
fn a_length_outside_its_range_is_bad_wherever_the_record_ends() {
    for length in [0u32, MAX_PAYLOAD_LEN + 1, u32::MAX] {
        let mut bytes = length.to_le_bytes().to_vec();
        bytes.extend_from_slice(&[1, 2, 3]);
        assert_eq!(
            frame_at(&bytes, 0),
            Framed::Bad(BadRecord::Length(length)),
            "{length}"
        );
    }
    assert_eq!(MAX_PAYLOAD_LEN, 1_048_576);
    let mut largest = vec![1u8];
    largest.resize(MAX_PAYLOAD_LEN as usize, 0);
    let bytes = framed(&largest);
    assert!(matches!(
        frame_at(&bytes, 0),
        Framed::Record { kind: 1, payload, .. } if payload.len() == MAX_PAYLOAD_LEN as usize - 1
    ));
}

#[test]
fn a_flipped_byte_anywhere_in_a_complete_record_fails_its_crc() {
    let record = nifty_spot_record();
    for at in [4, 5, 20, 71, 72, 75] {
        let mut flipped = record.clone();
        flipped[at] ^= 0x10;
        assert!(
            matches!(frame_at(&flipped, 0), Framed::Bad(BadRecord::Crc { .. })),
            "{at}"
        );
    }
}
