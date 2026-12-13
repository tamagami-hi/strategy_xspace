use super::*;
use crate::archive::chain::columns::Side;
use crate::registry::bytes::{Framed, frame_at, push_record};
use crate::registry::handmade::framed;
use time::macros::date;

const SPELLED: &str = "OPT:NFO:RELIANCE:2026-11-24:250000:PE";

fn reliance_put() -> Key {
    Key::StockOption {
        symbol: "RELIANCE".to_string(),
        expiry: date!(2026 - 11 - 24),
        strike_paise: 250_000,
        side: Side::Put,
    }
}

fn decoded(bytes: &[u8]) -> Result<Record, BadRecord> {
    match frame_at(bytes, 0) {
        Framed::Record { kind, payload, .. } => Record::decode(kind, payload),
        other => panic!("{other:?}"),
    }
}

fn typed(kind_of_security: u8, after: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    push_record(&mut out, KEY, |payload| {
        payload
            .u32(7)
            .string(SPELLED)
            .string("NFO")
            .string("RELIANCE")
            .string("2026-11-24")
            .i64(250_000)
            .u8(2)
            .u8(kind_of_security);
    });
    let mut body = out[4..out.len() - 4].to_vec();
    body.extend_from_slice(after);
    framed(&body)
}

fn as_index_option() -> Record {
    Record::Key(KeyRecord {
        id: 7,
        key: Key::from_parts(&KeyParts {
            exchange: "NFO",
            symbol: "RELIANCE",
            expiry: "2026-11-24",
            strike_paise: 250_000,
            side: 2,
            kind: 3,
        })
        .unwrap(),
    })
}

#[test]
fn a_stock_option_is_stored_as_kind_3_and_a_trailing_7_and_reads_back() {
    let record = Record::Key(KeyRecord {
        id: 7,
        key: reliance_put(),
    });
    let mut bytes = Vec::new();
    record.encode_into(&mut bytes);
    assert_eq!(bytes, typed(3, &[7]));
    assert_eq!(bytes[bytes.len() - 6], 3);
    assert_eq!(decoded(&bytes), Ok(record));
}

#[test]
fn without_its_trailing_7_the_record_reads_as_the_previous_release_reads_it() {
    let found = decoded(&typed(3, &[])).unwrap();
    assert_eq!(found, as_index_option());
    let Record::Key(KeyRecord { key, .. }) = found else {
        panic!("a key record");
    };
    assert_eq!(key.spelling(), SPELLED);
}

#[test]
fn a_trailing_byte_other_than_7_or_after_another_kind_is_a_later_field_and_ignored() {
    assert_eq!(decoded(&typed(3, &[9, 7])), Ok(as_index_option()));
    assert_eq!(decoded(&typed(3, &[0])), Ok(as_index_option()));
    let spot = framed(&{
        let mut out = Vec::new();
        Record::Key(KeyRecord {
            id: 1,
            key: Key::Stock {
                symbol: "RELIANCE".to_string(),
            },
        })
        .encode_into(&mut out);
        let mut body = out[4..out.len() - 4].to_vec();
        body.push(7);
        body
    });
    let read = decoded(&spot).unwrap();
    let Record::Key(KeyRecord { key, .. }) = read else {
        panic!("a key record");
    };
    assert_eq!(key.spelling(), "EQ:NSE:RELIANCE");
}

#[test]
fn a_stored_kind_of_7_is_refused_since_the_previous_release_could_not_read_it() {
    let found = decoded(&typed(7, &[]));
    assert_eq!(found.map_err(|error| error.kind()), Err("key_parts"));
}
