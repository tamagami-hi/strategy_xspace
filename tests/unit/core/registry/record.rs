use super::*;
use crate::archive::chain::columns::Side;
use crate::registry::bytes::{Framed, frame_at, push_record};
use crate::registry::handmade::{framed, index, nifty_spot_record};
use time::macros::date;

const RATE_BYTES: [u8; 8] = [0x46, 0xcd, 0x57, 0xc9, 0xc7, 0xee, 0xaa, 0x3f];

fn typed_day_record() -> Vec<u8> {
    let body: Vec<u8> = [
        &[2][..],
        &[10, 0, 0, 0, 0, 0, 0, 0],
        b"2026-08-27",
        &[13, 0, 0, 0, 0, 0, 0, 0],
        b"INDICES/NIFTY",
        &[1, 0, 0, 0, 0, 0, 0, 0],
        &[18, 0, 0, 0, 0, 0, 0, 0],
        b"2026-08-27.bin.zst",
        &[1, 0, 0, 0],
        &[11, 0, 0, 0, 0, 0, 0, 0],
        &RATE_BYTES,
        &[10, 0, 0, 0, 0, 0, 0, 0],
        b"2026-09-01",
        &[11, 0, 0, 0, 0, 0, 0, 0],
        &[0, 0, 0, 0, 0, 0, 0, 0],
        &[6, 0, 0, 0, 0, 0, 0, 0],
        &[1],
        &[3, 0, 0, 0, 0, 0, 0, 0],
        &[1, 0, 0, 0],
        &[2, 0, 0, 0],
        &[3, 0, 0, 0],
    ]
    .concat();
    framed(&body)
}

fn typed_day() -> DayRecord {
    DayRecord {
        date: date!(2026 - 08 - 27),
        source: "INDICES/NIFTY".to_string(),
        segments: vec![SegmentRecord {
            name: "2026-08-27.bin.zst".to_string(),
            schema_version: 1,
            frames: 11,
            tickvault_rate: 0.052603,
        }],
        expiry_date: Some(date!(2026 - 09 - 01)),
        frames: 11,
        duplicates: 0,
        refused: 6,
        axis_untrusted: true,
        ids: vec![1, 2, 3],
    }
}

fn decoded(bytes: &[u8]) -> Result<Record, BadRecord> {
    match frame_at(bytes, 0) {
        Framed::Record {
            kind,
            payload,
            next,
        } => {
            assert_eq!(next, bytes.len());
            Record::decode(kind, payload)
        }
        other => panic!("{other:?}"),
    }
}

fn encoded(record: &Record) -> Vec<u8> {
    let mut out = Vec::new();
    record.encode_into(&mut out);
    out
}

fn key_record(key: &str, exchange: &str, symbol: &str, strike: i64, side: u8, kind: u8) -> Vec<u8> {
    let mut out = Vec::new();
    push_record(&mut out, KEY, |payload| {
        payload
            .u32(1)
            .string(key)
            .string(exchange)
            .string(symbol)
            .string(if kind == 3 { "2026-11-03" } else { "" })
            .i64(strike)
            .u8(side)
            .u8(kind);
    });
    out
}

fn with_trailing_bytes(record: &[u8], extra: &[u8]) -> Vec<u8> {
    let mut body = record[4..record.len() - 4].to_vec();
    body.extend_from_slice(extra);
    framed(&body)
}

#[test]
fn the_rate_typed_from_the_manifest_is_the_header_s_risk_free_rate() {
    assert_eq!(RATE_BYTES, 0.052603f64.to_le_bytes());
}

#[test]
fn the_hand_typed_nifty_spot_key_record_decodes_and_re_encodes() {
    let typed = nifty_spot_record();
    assert_eq!(typed.len(), 4 + 68 + 4);
    let record = Record::Key(KeyRecord {
        id: 1,
        key: Key::IndexSpot(index("NIFTY")),
    });
    assert_eq!(decoded(&typed), Ok(record.clone()));
    assert_eq!(encoded(&record), typed);
}

#[test]
fn the_hand_typed_day_record_decodes_and_re_encodes() {
    let typed = typed_day_record();
    let record = Record::Day(typed_day());
    assert_eq!(decoded(&typed), Ok(record.clone()));
    assert_eq!(encoded(&record), typed);
}

#[test]
fn each_kind_of_record_round_trips() {
    let records = [
        Record::Key(KeyRecord {
            id: 72,
            key: Key::IndexOption {
                index: index("NIFTY"),
                expiry: date!(2026 - 11 - 03),
                strike_paise: 2_420_000,
                side: Side::Call,
            },
        }),
        Record::Key(KeyRecord {
            id: 3,
            key: Key::StockFuture {
                symbol: "BAJAJ-AUTO".to_string(),
                expiry: date!(2026 - 11 - 24),
                exchange: crate::exchange::Exchange::Nse,
            },
        }),
        Record::Key(KeyRecord {
            id: 4,
            key: Key::Stock {
                symbol: "M&M".to_string(),
            },
        }),
        Record::Key(KeyRecord {
            id: 5,
            key: Key::IndexFuture {
                index: index("SENSEX"),
                expiry: date!(2026 - 11 - 26),
            },
        }),
        Record::Key(KeyRecord {
            id: 2,
            key: Key::IndiaVix,
        }),
        Record::Day(DayRecord {
            date: date!(2026 - 08 - 31),
            source: "INDICES/NIFTY".to_string(),
            segments: vec![
                SegmentRecord {
                    name: "2026-08-31.bin.zst".to_string(),
                    schema_version: 1,
                    frames: 4,
                    tickvault_rate: 0.052603,
                },
                SegmentRecord {
                    name: "2026-08-31.p2.bin.zst".to_string(),
                    schema_version: 2,
                    frames: 4,
                    tickvault_rate: -0.0,
                },
            ],
            expiry_date: None,
            frames: 7,
            duplicates: 1,
            refused: 0,
            axis_untrusted: false,
            ids: Vec::new(),
        }),
        Record::Attribute(AttributeRecord {
            id: 72,
            name: "kite_token".to_string(),
            value: "12345".to_string(),
            first_date: Some(date!(2026 - 10 - 29)),
            last_date: Some(date!(2026 - 11 - 03)),
        }),
        Record::Attribute(AttributeRecord {
            id: 1,
            name: "lot_size".to_string(),
            value: "75".to_string(),
            first_date: None,
            last_date: None,
        }),
    ];
    for record in records {
        assert_eq!(decoded(&encoded(&record)), Ok(record.clone()), "{record:?}");
    }
}

#[test]
fn a_rate_is_compared_by_its_bits() {
    let mut zero = typed_day();
    zero.segments[0].tickvault_rate = 0.0;
    let mut negative_zero = typed_day();
    negative_zero.segments[0].tickvault_rate = -0.0;
    assert_ne!(zero, negative_zero);
    let mut nan = typed_day();
    nan.segments[0].tickvault_rate = f64::NAN;
    assert_eq!(nan, nan.clone());
}

#[test]
fn a_kind_other_than_1_2_or_3_is_refused() {
    for kind in [0u8, 4, 9, 255] {
        let mut body = vec![kind];
        body.extend_from_slice(&[0; 8]);
        assert_eq!(
            decoded(&framed(&body)),
            Err(BadRecord::UnknownKind(kind)),
            "{kind}"
        );
    }
}

#[test]
fn a_key_record_whose_parts_spell_another_key_is_refused() {
    let found = decoded(&key_record("IDX:NSE:NIFTY", "NSE", "BANKNIFTY", 0, 0, 1));
    assert_eq!(
        found,
        Err(BadRecord::Spelling {
            stored: "IDX:NSE:NIFTY".to_string(),
            spelled: "IDX:NSE:BANKNIFTY".to_string(),
        })
    );
    let option = decoded(&key_record(
        "OPT:NFO:NIFTY:2026-11-03:2420000:CE",
        "NFO",
        "NIFTY",
        2_420_000,
        2,
        3,
    ));
    assert_eq!(option.map_err(|error| error.kind()), Err("spelling"));
}

#[test]
fn a_key_record_whose_parts_do_not_fit_its_kind_is_refused() {
    let cases = [
        key_record("IDX:NSE:NIFTY", "NSE", "NIFTY", 0, 1, 1),
        key_record("OPT:NFO:NIFTY:2026-11-03:0:CE", "NFO", "NIFTY", 0, 1, 3),
        key_record("IDX:NFO:NIFTY", "NFO", "NIFTY", 0, 0, 1),
    ];
    for bytes in cases {
        assert_eq!(
            decoded(&bytes).map_err(|error| error.kind()),
            Err("key_parts")
        );
    }
}

#[test]
fn axis_untrusted_other_than_0_or_1_is_refused() {
    let mut typed = typed_day_record();
    let at = typed.len() - 4 - 20 - 1;
    assert_eq!(typed[at], 1);
    typed[at] = 2;
    let body = typed[4..typed.len() - 4].to_vec();
    assert_eq!(
        decoded(&framed(&body)),
        Err(BadRecord::Field("axis_untrusted"))
    );
}

#[test]
fn ids_that_are_not_strictly_ascending_are_refused() {
    for ids in [vec![1, 3, 2], vec![1, 1, 2], vec![2, 1]] {
        let mut day = typed_day();
        day.ids = ids.clone();
        assert_eq!(
            decoded(&encoded(&Record::Day(day))),
            Err(BadRecord::IdsNotAscending),
            "{ids:?}"
        );
    }
}

#[test]
fn a_payload_that_ends_before_its_fields_is_refused_naming_the_field() {
    let typed = nifty_spot_record();
    let body = &typed[4..typed.len() - 4];
    assert_eq!(
        decoded(&framed(&body[..body.len() - 1])),
        Err(BadRecord::Field("kind_of_security"))
    );
    assert_eq!(decoded(&framed(&body[..3])), Err(BadRecord::Field("id")));
    let day = typed_day_record();
    let day_body = &day[4..day.len() - 4];
    assert_eq!(
        decoded(&framed(&day_body[..day_body.len() - 2])),
        Err(BadRecord::Field("ids"))
    );
    assert_eq!(decoded(&framed(&[2, 1])), Err(BadRecord::Field("date")));
}

#[test]
fn bytes_after_the_known_fields_are_ignored() {
    let extra = [9u8, 9, 9, 0, 1];
    let key = nifty_spot_record();
    assert_eq!(decoded(&with_trailing_bytes(&key, &extra)), decoded(&key));
    let day = typed_day_record();
    assert_eq!(
        decoded(&with_trailing_bytes(&day, &extra)),
        Ok(Record::Day(typed_day()))
    );
    let attribute = encoded(&Record::Attribute(AttributeRecord {
        id: 1,
        name: "lot_size".to_string(),
        value: "75".to_string(),
        first_date: None,
        last_date: None,
    }));
    assert_eq!(
        decoded(&with_trailing_bytes(&attribute, &extra)),
        decoded(&attribute)
    );
}

#[test]
fn a_batch_is_its_keys_then_its_attributes_then_its_day() {
    let batch = Batch {
        keys: vec![KeyRecord {
            id: 1,
            key: Key::IndexSpot(index("NIFTY")),
        }],
        attributes: vec![AttributeRecord {
            id: 1,
            name: "lot_size".to_string(),
            value: "75".to_string(),
            first_date: None,
            last_date: None,
        }],
        day: typed_day(),
    };
    let mut out = Vec::new();
    batch.encode_into(&mut out);
    let mut expected = nifty_spot_record();
    expected.extend_from_slice(&encoded(&Record::Attribute(batch.attributes[0].clone())));
    expected.extend_from_slice(&typed_day_record());
    assert_eq!(out, expected);
}
