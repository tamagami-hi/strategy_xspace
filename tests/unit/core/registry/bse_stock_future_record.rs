use super::*;
use crate::exchange::Exchange;
use crate::registry::bytes::{Framed, frame_at, push_record};
use crate::registry::handmade::framed;
use time::macros::date;

const SPELLED: &str = "FUT:BFO:INFY:2026-11-26";

fn infy_on_bse() -> Key {
    Key::StockFuture {
        symbol: "INFY".to_string(),
        expiry: date!(2026 - 11 - 26),
        exchange: Exchange::Bse,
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
            .u32(9)
            .string(SPELLED)
            .string("BFO")
            .string("INFY")
            .string("2026-11-26")
            .i64(0)
            .u8(0)
            .u8(kind_of_security);
    });
    let mut body = out[4..out.len() - 4].to_vec();
    body.extend_from_slice(after);
    framed(&body)
}

#[test]
fn a_bse_stock_future_is_spelled_by_its_own_exchange_and_parses_back() {
    let key = infy_on_bse();
    assert_eq!(key.spelling(), SPELLED);
    assert_eq!(key.exchange(), Exchange::Bse);
    assert_eq!(key.kind(), SecurityKind::StockFuture);
    assert_eq!(Key::parse(SPELLED), Some(key));
    let nse = Key::parse("FUT:NFO:INFY:2026-11-26").unwrap();
    assert_eq!(nse.exchange(), Exchange::Nse);
    assert_ne!(Some(nse), Key::parse(SPELLED));
}

#[test]
fn a_bse_stock_future_is_stored_as_kind_4_and_a_trailing_6_and_reads_back() {
    let record = Record::Key(KeyRecord {
        id: 9,
        key: infy_on_bse(),
    });
    let mut bytes = Vec::new();
    record.encode_into(&mut bytes);
    assert_eq!(bytes, typed(4, &[6]));
    assert_eq!(decoded(&bytes), Ok(record));
}

#[test]
fn without_its_trailing_6_it_reads_as_the_previous_release_reads_it_an_index_future() {
    let Record::Key(KeyRecord { key, .. }) = decoded(&typed(4, &[])).unwrap() else {
        panic!("a key record");
    };
    assert_eq!(key.kind(), SecurityKind::IndexFuture);
    assert_eq!(key.spelling(), SPELLED);
}

#[test]
fn an_nse_stock_future_keeps_kind_6_and_no_trailing_byte() {
    let key = Key::StockFuture {
        symbol: "M&M".to_string(),
        expiry: date!(2026 - 11 - 24),
        exchange: Exchange::Nse,
    };
    let mut bytes = Vec::new();
    Record::Key(KeyRecord { id: 3, key }).encode_into(&mut bytes);
    assert_eq!(bytes[bytes.len() - 5], 6);
}

#[test]
fn a_stored_kind_6_on_bfo_is_refused_since_the_previous_release_could_not_read_it() {
    let found = decoded(&typed(6, &[]));
    assert_eq!(found.map_err(|error| error.kind()), Err("key_parts"));
}

#[test]
fn a_bse_stock_future_the_previous_release_could_not_read_is_refused() {
    for symbol in ["M&M", "BAJAJ-AUTO"] {
        let given = KeyParts {
            exchange: "BFO",
            symbol,
            expiry: "2026-11-26",
            strike_paise: 0,
            side: 0,
            kind: SecurityKind::StockFuture.code(),
        };
        assert_eq!(
            Key::from_parts(&given).map_err(|error| error.kind()),
            Err("key_parts"),
            "{symbol}"
        );
    }
}
