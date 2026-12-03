use super::*;
use crate::store::manifest::tests::{LIMIT, facts, ok};
use crate::store::publication::Build;
use std::fs;
use time::macros::date;

const ENCODING: Encoding = Encoding {
    capacity: 1024,
    orientation: Orientation::SecurityMajor,
    codec: Codec::Lz4,
};
const SHAPE: Shape = Shape {
    securities: 2,
    first: 33_300,
    span: 1030,
};

fn writer(build: &Build, field: &str, kind: Kind) -> ColumnWriter {
    match ColumnWriter::create(build, "INDICES/NIFTY", field, ENCODING, SHAPE, kind) {
        Ok(writer) => writer,
        Err(error) => panic!("the column was refused: {error}"),
    }
}

fn written(cache: &std::path::Path, values: &[Option<i64>; 2]) -> Vec<u8> {
    let (_, _, archive) = facts("2026-10-29");
    let build = ok(Build::begin(
        cache,
        &archive,
        date!(2026 - 10 - 29),
        "column",
        LIMIT,
    ));
    let mut writer = writer(&build, "ltp", Kind::Price);
    for index in 0..2 {
        let layout = SHAPE.layout(ENCODING, index, LIMIT).unwrap();
        let mut block = Block::blank(layout, Kind::Price);
        block.set_price(1, 2, values[index as usize]).unwrap();
        ok(writer.push(&block, LIMIT));
    }
    let artifact = ok(writer.finish());
    let bytes = fs::read(build.directory().join("index/NIFTY/ltp.col")).unwrap();
    assert_eq!(artifact.bytes, bytes.len() as u64);
    bytes
}

#[test]
fn the_footer_and_table_are_exactly_the_bytes_the_plan_fixes() {
    let cache = tempfile::tempdir().unwrap();
    let bytes = written(cache.path(), &[Some(7), Some(9)]);
    let footer = &bytes[bytes.len() - 40..];
    let mut expected = b"SSPCOLF\0\x01\0\x01\x01\x01\0\0\0".to_vec();
    for value in [1024u32, 2, 33_300, 1030, 2] {
        expected.extend(value.to_le_bytes());
    }
    assert_eq!(&footer[..36], expected);
    let table = &bytes[bytes.len() - 40 - 24..bytes.len() - 40];
    let offset = |at: usize| u64::from_le_bytes(table[at..at + 8].try_into().unwrap()) as usize;
    assert_eq!(offset(0), 0);
    assert_eq!(&bytes[..8], b"SSPXBLK\0");
    assert_eq!(&bytes[offset(8)..offset(8) + 8], b"SSPXBLK\0");
    assert_eq!(offset(16), bytes.len() - 64);
    let checksum = crc32c::crc32c_append(crc32c::crc32c(table), &footer[..36]);
    assert_eq!(footer[36..], checksum.to_le_bytes());
}

#[test]
fn each_block_reads_back_at_its_place_with_a_short_last_block() {
    let cache = tempfile::tempdir().unwrap();
    let bytes = written(cache.path(), &[Some(7), None]);
    let column = ColumnFile::parse(&bytes[..]).unwrap();
    assert_eq!(column.encoding(), ENCODING);
    assert_eq!(column.shape(), SHAPE);
    let first = column.block(0, LIMIT).unwrap();
    assert_eq!(first.layout().seconds(), 1024);
    assert_eq!(first.price(1, 2).unwrap(), Some(7));
    let last = column.block(1, LIMIT).unwrap();
    assert_eq!(last.layout().seconds(), 6);
    assert_eq!(last.price(1, 2).unwrap(), None);
    assert_eq!(column.block(2, LIMIT).unwrap_err(), Error::Index);
}

#[test]
fn a_damaged_table_footer_or_block_is_refused_and_never_repaired() {
    let cache = tempfile::tempdir().unwrap();
    let bytes = written(cache.path(), &[Some(7), Some(9)]);
    for at in [bytes.len() - 1, bytes.len() - 20, bytes.len() - 50] {
        let mut damaged = bytes.clone();
        damaged[at] ^= 1;
        assert_eq!(
            ColumnFile::parse(&damaged[..]).unwrap_err(),
            Error::Checksum
        );
    }
    assert_eq!(ColumnFile::parse(&bytes[..30]).unwrap_err(), Error::Length);
    let mut foreign = bytes.clone();
    let at = bytes.len() - 40;
    foreign[at] ^= 1;
    assert_eq!(ColumnFile::parse(&foreign[..]).unwrap_err(), Error::Header);
    let mut damaged = bytes.clone();
    damaged[50] ^= 1;
    let column = ColumnFile::parse(&damaged[..]).unwrap();
    assert!(column.block(0, LIMIT).is_err());
}

#[test]
fn a_block_of_the_wrong_kind_or_place_is_refused_by_the_writer() {
    let cache = tempfile::tempdir().unwrap();
    let (_, _, archive) = facts("2026-10-29");
    let build = ok(Build::begin(
        cache.path(),
        &archive,
        date!(2026 - 10 - 29),
        "refused",
        LIMIT,
    ));
    let mut writer = writer(&build, "oi", Kind::Quantity);
    let first = SHAPE.layout(ENCODING, 0, LIMIT).unwrap();
    let last = SHAPE.layout(ENCODING, 1, LIMIT).unwrap();
    assert!(
        writer
            .push(&Block::blank(first, Kind::Price), LIMIT)
            .is_err()
    );
    assert!(
        writer
            .push(&Block::blank(last, Kind::Quantity), LIMIT)
            .is_err()
    );
    ok(writer.push(&Block::blank(first, Kind::Quantity), LIMIT));
    assert!(writer.finish().is_err());
}

#[test]
fn a_column_read_halted_after_its_first_block_takes_no_further_block() {
    let cache = tempfile::tempdir().unwrap();
    let bytes = written(cache.path(), &[Some(7), None]);
    let column = ColumnFile::parse(&bytes[..]).unwrap();
    let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (first, second) = crate::archive::halt::within(std::sync::Arc::clone(&flag), || {
        let first = column.block(0, LIMIT);
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
        (first, column.block(1, LIMIT))
    });
    assert_eq!(first.unwrap().price(1, 2).unwrap(), Some(7));
    assert!(matches!(second, Err(Error::Read(_))), "{second:?}");
    assert!(column.block(1, LIMIT).is_ok());
}
