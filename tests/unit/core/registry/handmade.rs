use crate::archive::chain::columns::Side;
use crate::archive::support::named;
use crate::registry::bytes::header;
use crate::registry::key::{Index, Key};
use crate::registry::record::{Batch, DayRecord, KeyRecord, SegmentRecord};
use time::Date;
use time::macros::date;

pub const CREATED_UNIX_MS: u64 = 1_793_245_500_000;

pub fn index(name: &str) -> Index {
    Index::classified(named(name)).unwrap_or_else(|| panic!("{name} has no classifier row"))
}

pub fn call(name: &str, strike_paise: i64) -> Key {
    Key::IndexOption {
        index: index(name),
        expiry: date!(2026 - 11 - 03),
        strike_paise,
        side: Side::Call,
    }
}

pub fn put(name: &str, strike_paise: i64) -> Key {
    Key::IndexOption {
        index: index(name),
        expiry: date!(2026 - 11 - 03),
        strike_paise,
        side: Side::Put,
    }
}

pub fn day_record(date: Date, source: &str, ids: &[u32]) -> DayRecord {
    DayRecord {
        date,
        source: source.to_string(),
        segments: vec![SegmentRecord {
            name: format!("{date}.bin.zst"),
            schema_version: 2,
            frames: 3,
            tickvault_rate: 0.052603,
        }],
        expiry_date: Some(date!(2026 - 11 - 03)),
        frames: 3,
        duplicates: 0,
        refused: 0,
        axis_untrusted: false,
        ids: ids.to_vec(),
    }
}

pub fn batch(date: Date, source: &str, keys: &[(u32, Key)], ids: &[u32]) -> Batch {
    Batch {
        keys: keys
            .iter()
            .map(|(id, key)| KeyRecord {
                id: *id,
                key: key.clone(),
            })
            .collect(),
        attributes: Vec::new(),
        day: day_record(date, source, ids),
    }
}

pub fn three_batches() -> Vec<Batch> {
    vec![
        batch(
            date!(2026 - 08 - 27),
            "INDICES/NIFTY",
            &[
                (1, Key::IndexSpot(index("NIFTY"))),
                (2, Key::IndiaVix),
                (3, call("NIFTY", 2_450_000)),
                (4, put("NIFTY", 2_450_000)),
            ],
            &[1, 2, 3, 4],
        ),
        batch(
            date!(2026 - 09 - 01),
            "INDICES/BANKNIFTY",
            &[
                (5, Key::IndexSpot(index("BANKNIFTY"))),
                (6, call("BANKNIFTY", 5_470_000)),
            ],
            &[2, 5, 6],
        ),
        batch(
            date!(2026 - 10 - 29),
            "INDICES/NIFTY",
            &[(7, call("NIFTY", 2_420_000))],
            &[1, 2, 7],
        ),
    ]
}

pub fn log_bytes(batches: &[Batch]) -> Vec<u8> {
    let mut bytes = header(CREATED_UNIX_MS).to_vec();
    for batch in batches {
        batch.encode_into(&mut bytes);
    }
    bytes
}

pub struct Walked {
    pub offset: usize,
    pub kind: u8,
    pub end: usize,
}

pub fn walk(bytes: &[u8]) -> Vec<Walked> {
    let mut found = Vec::new();
    let mut offset = 16;
    while offset + 5 <= bytes.len() {
        let length = u32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
        let end = offset + 8 + length;
        found.push(Walked {
            offset,
            kind: bytes[offset + 4],
            end,
        });
        offset = end;
    }
    found
}

pub fn day_ends(bytes: &[u8]) -> Vec<usize> {
    walk(bytes)
        .into_iter()
        .filter(|record| record.kind == 2 && record.end <= bytes.len())
        .map(|record| record.end)
        .collect()
}

pub fn bitwise_crc32c(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in bytes {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0x82F6_3B78
            } else {
                crc >> 1
            };
        }
    }
    !crc
}

pub fn framed(kind_and_payload: &[u8]) -> Vec<u8> {
    let mut record = (kind_and_payload.len() as u32).to_le_bytes().to_vec();
    record.extend_from_slice(kind_and_payload);
    record.extend_from_slice(&bitwise_crc32c(kind_and_payload).to_le_bytes());
    record
}

pub fn nifty_spot_body() -> Vec<u8> {
    [
        &[1][..],
        &[1, 0, 0, 0],
        &[13, 0, 0, 0, 0, 0, 0, 0],
        b"IDX:NSE:NIFTY",
        &[3, 0, 0, 0, 0, 0, 0, 0],
        b"NSE",
        &[5, 0, 0, 0, 0, 0, 0, 0],
        b"NIFTY",
        &[0, 0, 0, 0, 0, 0, 0, 0],
        &[0, 0, 0, 0, 0, 0, 0, 0],
        &[0],
        &[1],
    ]
    .concat()
}

pub fn nifty_spot_record() -> Vec<u8> {
    let body = nifty_spot_body();
    let mut record = vec![68, 0, 0, 0];
    record.extend_from_slice(&body);
    record.extend_from_slice(&bitwise_crc32c(&body).to_le_bytes());
    record
}
