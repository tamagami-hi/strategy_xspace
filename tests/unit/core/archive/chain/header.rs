use super::*;
use crate::archive::error::FileError;
use crate::archive::layout::{Underlying, parse_date};
use crate::archive::support::{file, files, read_failed, records};
use serde_json::Value;
use time::macros::{date, datetime};

fn header_bytes(schema: u32, fields: [&str; 3], strikes: Option<&[i64]>) -> Vec<u8> {
    let mut bytes = 0u32.to_le_bytes().to_vec();
    bytes.extend_from_slice(&schema.to_le_bytes());
    for field in fields {
        bytes.extend_from_slice(&(field.len() as u64).to_le_bytes());
        bytes.extend_from_slice(field.as_bytes());
    }
    bytes.extend_from_slice(&0.052603f64.to_le_bytes());
    if let Some(strikes) = strikes {
        bytes.extend_from_slice(&(strikes.len() as u64).to_le_bytes());
        for strike in strikes {
            bytes.extend_from_slice(&strike.to_le_bytes());
        }
    }
    bytes
}

fn path_identity(entry: &Value) -> (Underlying, Date) {
    let parts: Vec<_> = entry["file"].as_str().unwrap().split('/').collect();
    (
        Underlying::from_name(parts[1]).unwrap(),
        parse_date(&parts[2][..10]).unwrap(),
    )
}

#[test]
fn every_fixture_header_is_the_one_tickvault_wrote() {
    let mut checked = 0;
    for entry in files().iter().filter(|f| f["file_error"].is_null()) {
        let first = &records(entry)[0].1;
        let header = parse_header(first).unwrap();
        let written = &entry["header"];
        assert_eq!(
            u64::from(header.schema_version),
            written["schema_version"].as_u64().unwrap()
        );
        assert_eq!(
            header.trading_date,
            parse_date(written["trading_date"].as_str().unwrap()).unwrap()
        );
        assert_eq!(header.underlying, written["underlying"].as_str().unwrap());
        assert_eq!(
            header.expiry_date,
            parse_date(written["expiry_date"].as_str().unwrap()).unwrap()
        );
        let hex = written["risk_free_rate_bits"].as_str().unwrap();
        let bytes: Vec<u8> = (0..16)
            .step_by(2)
            .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
            .collect();
        let rate = f64::from_le_bytes(bytes.try_into().unwrap());
        assert_eq!(header.tickvault_rate.to_bits(), rate.to_bits());
        let axis: Option<Vec<i64>> = written["strikes"]
            .as_array()
            .map(|s| s.iter().map(|v| v.as_i64().unwrap()).collect());
        assert_eq!(header.header_axis, axis, "{}", entry["path"]);
        let (underlying, day) = path_identity(entry);
        assert_eq!(header.check_path(underlying, day), Ok(()));
        checked += 1;
    }
    assert_eq!(checked, 21);
}

#[test]
fn the_refused_headers_are_refused_at_file_level() {
    let refused = |case: &str| {
        let entry = file(&format!("broken/{case}/INDICES/NIFTY/2026-09-02.bin.zst"));
        let first = &records(entry)[0].1;
        parse_header(first).and_then(|header| {
            header.check_path(Underlying::Nifty, date!(2026 - 09 - 02))?;
            Ok(header)
        })
    };
    assert_eq!(refused("no_header").unwrap_err(), FileError::NoHeader);
    assert_eq!(
        refused("unknown_schema").unwrap_err(),
        FileError::UnknownSchema(3)
    );
    assert_eq!(
        refused("unknown_schema").unwrap_err().kind(),
        "unknown_schema"
    );
    let date = refused("date_mismatch").unwrap_err();
    assert_eq!(date.kind(), "header_mismatch");
    assert_eq!(
        date.to_string(),
        "the header's trading_date is 2026-09-01, the path says 2026-09-02"
    );
    let underlying = refused("underlying_mismatch").unwrap_err();
    assert_eq!(underlying.kind(), "header_mismatch");
    assert!(underlying.to_string().contains("BANKNIFTY"), "{underlying}");
    let axis = refused("v1_header_axis").unwrap_err();
    assert_eq!(
        axis,
        FileError::BadHeaderAxis(FrameRefusal::AxisNotAscending)
    );
    assert_eq!(axis.kind(), "bad_header_axis");
    for entry in files()
        .iter()
        .filter(|f| !f["file_error"].is_null() && !read_failed(f))
    {
        let path = entry["path"].as_str().unwrap();
        let (underlying, day) = path_identity(entry);
        let first = &records(entry)[0].1;
        let found = parse_header(first).and_then(|h| h.check_path(underlying, day));
        assert_eq!(
            found.unwrap_err().kind(),
            entry["file_error"].as_str().unwrap(),
            "{path}"
        );
    }
}

#[test]
fn a_malformed_header_is_bad_never_guessed() {
    let fields = ["2026-09-01", "NIFTY", "2026-09-01"];
    assert!(parse_header(&header_bytes(2, fields, None)).is_ok());
    let cases: Vec<(Vec<u8>, &str)> = vec![
        (
            header_bytes(2, ["2026-9-1", "NIFTY", "2026-09-01"], None),
            "trading_date",
        ),
        (
            header_bytes(2, ["2026-09-01", "NIFTY", "2026-02-30"], None),
            "expiry_date",
        ),
        (
            [header_bytes(2, fields, None), vec![0]].concat(),
            "trailing bytes",
        ),
        (
            header_bytes(2, fields, None)[..60].to_vec(),
            "risk_free_rate",
        ),
        (header_bytes(1, fields, None), "strikes"),
        (0u32.to_le_bytes()[..].to_vec(), "schema_version"),
    ];
    for (bytes, detail) in cases {
        assert_eq!(parse_header(&bytes), Err(FileError::BadHeader(detail)));
    }
    let mut not_utf8 = header_bytes(2, fields, None);
    not_utf8[34] = 0xFF;
    assert_eq!(
        parse_header(&not_utf8),
        Err(FileError::BadHeader("underlying"))
    );
    assert_eq!(parse_header(&[]), Err(FileError::NoHeader));
    assert_eq!(parse_header(&1u32.to_le_bytes()), Err(FileError::NoHeader));
    let v1 = header_bytes(1, fields, Some(&[2_450_000, 2_455_000]));
    assert_eq!(
        parse_header(&v1).unwrap().header_axis,
        Some(vec![2_450_000, 2_455_000])
    );
}

#[test]
fn a_schema_1_axis_is_checked_as_a_frame_axis_is() {
    let fields = ["2026-08-27", "NIFTY", "2026-09-01"];
    let wide: Vec<i64> = (0..102).map(|k| 2_200_000 + 5_000 * k).collect();
    let cases: [(&[i64], FrameRefusal); 4] = [
        (&[], FrameRefusal::AxisEmpty),
        (&wide, FrameRefusal::AxisTooWide),
        (&[0, 5_000], FrameRefusal::AxisNotPositive),
        (&[5_000, 5_000], FrameRefusal::AxisNotAscending),
    ];
    for (axis, refusal) in cases {
        let bytes = header_bytes(1, fields, Some(axis));
        assert_eq!(parse_header(&bytes), Err(FileError::BadHeaderAxis(refusal)));
    }
    assert!(parse_header(&header_bytes(1, fields, Some(&wide[..101]))).is_ok());
}

#[test]
fn the_schema_version_is_read_even_when_the_header_is_refused() {
    let fields = ["2026-09-01", "NIFTY", "2026-09-01"];
    assert_eq!(schema_version(&header_bytes(3, fields, None)), Some(3));
    assert_eq!(schema_version(&header_bytes(1, fields, Some(&[]))), Some(1));
    assert_eq!(schema_version(&1u32.to_le_bytes()), None);
    assert_eq!(schema_version(&0u32.to_le_bytes()), None);
}

#[test]
fn a_frame_belongs_to_the_ist_date_of_its_timestamp() {
    let ms = |moment: time::OffsetDateTime| {
        u64::try_from(moment.unix_timestamp_nanos() / 1_000_000).unwrap()
    };
    let half_past_midnight = datetime!(2026-09-03 0:00:00.5 +5:30);
    let last_of_day = datetime!(2026-09-02 23:59:59.999 +5:30);
    let utc_evening = datetime!(2026-09-02 18:30:00 UTC);
    assert_eq!(
        ist_date(ms(half_past_midnight)),
        Some(date!(2026 - 09 - 03))
    );
    assert_eq!(ist_date(ms(last_of_day)), Some(date!(2026 - 09 - 02)));
    assert_eq!(ist_date(ms(utc_evening)), Some(date!(2026 - 09 - 03)));
    assert_eq!(ist_date(u64::MAX), None);
}
