use super::{CompactError, decode, encode};
use crate::span::support::{BEGIN_OF_DAY, read};
use crate::span::table::SpanTable;
use std::collections::BTreeSet;

const SOURCE: &str = "b2a9ccc9";

fn wanted(symbols: &[&str]) -> BTreeSet<String> {
    symbols.iter().map(|symbol| symbol.to_string()).collect()
}

fn whole() -> SpanTable {
    read(BEGIN_OF_DAY).unwrap()
}

#[test]
fn a_compact_table_reads_back_every_value_of_the_file_it_was_made_from() {
    let table = whole();
    let bytes = encode(&table, SOURCE).unwrap();
    let read = decode(&bytes, SOURCE, &wanted(&["NIFTY", "M&M"])).unwrap();
    assert_eq!(read, table);
}

#[test]
fn only_the_underlyings_asked_for_are_decoded() {
    let table = whole();
    let mut bytes = encode(&table, SOURCE).unwrap();
    let read = decode(&bytes, SOURCE, &wanted(&["NIFTY", "SENSEX"])).unwrap();
    assert_eq!(read.commodities.keys().collect::<Vec<_>>(), ["NIFTY"]);
    assert_eq!(read.commodities["NIFTY"], table.commodities["NIFTY"]);
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    assert!(decode(&bytes, SOURCE, &wanted(&["M&M"])).is_ok());
    let damaged = decode(&bytes, SOURCE, &wanted(&["NIFTY"])).unwrap_err();
    assert!(matches!(damaged, CompactError::Damaged), "{damaged}");
}

#[test]
fn a_table_made_from_another_file_is_not_read() {
    let bytes = encode(&whole(), SOURCE).unwrap();
    let error = decode(&bytes, "0d78f6b8", &wanted(&["NIFTY"])).unwrap_err();
    assert!(matches!(error, CompactError::OtherSource), "{error}");
}

#[test]
fn a_table_of_another_version_is_not_read_as_this_one() {
    let mut bytes = encode(&whole(), SOURCE).unwrap();
    bytes[7] = b'2';
    let error = decode(&bytes, SOURCE, &wanted(&["NIFTY"])).unwrap_err();
    assert!(matches!(error, CompactError::NotATable), "{error}");
}

#[test]
fn every_damaged_index_byte_and_every_cut_is_refused() {
    let bytes = encode(&whole(), SOURCE).unwrap();
    let body = bytes.len() - bytes.len() / 2;
    for at in 8..16 + 40 {
        let mut broken = bytes.clone();
        broken[at] ^= 0x10;
        assert!(
            decode(&broken, SOURCE, &wanted(&["NIFTY"])).is_err(),
            "byte {at}"
        );
    }
    for end in [0, 7, 11, 15, 60, body, bytes.len() - 1] {
        let cut = decode(&bytes[..end], SOURCE, &wanted(&["NIFTY"]));
        assert!(cut.is_err(), "cut at {end}");
    }
}
