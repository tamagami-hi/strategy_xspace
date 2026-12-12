use crate::archive::support::fixtures;
use crate::candles::support::ohlc;
use crate::registry::candles::register_candles;
use crate::registry::handmade::walk;
use crate::registry::log::{LOG_FILE, Tail, read_log};
use crate::registry::rebuild::{rebuild_check, rebuild_check_with};
use crate::registry::register::register_archive;
use crate::registry::support::{log_file, registered, three_roots};
use crate::registry::writer::RegistryWriter;
use std::fs;
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const MATRIX_BYTES: usize = 36_325;
const MATRIX_IDS: u32 = 281;
const MATRIX_DAYS: usize = 8;

fn golden() -> Vec<u8> {
    fs::read(fixtures().join("registry/registry.v1.candles.log")).unwrap()
}

fn matrix_golden() -> Vec<u8> {
    fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap()
}

fn folder_with(bytes: &[u8]) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(LOG_FILE), bytes).unwrap();
    folder
}

fn candle_only_keys() -> Vec<String> {
    let mut keys = vec!["EQ:NSE:TCS".to_string()];
    for k in 0..=100_u64 {
        let strike = 6_750_000 + 10_000 * k;
        for side in ["CE", "PE"] {
            keys.push(format!("OPT:BFO:SENSEX:2024-04-05:{strike}:{side}"));
        }
    }
    keys.push("FUT:BFO:SENSEX:2024-04-26".to_string());
    keys
}

type Logged = (Date, &'static str, u64, Option<Date>, usize);

fn candle_days() -> Vec<Logged> {
    let (march, november) = (Some(date!(2024 - 04 - 05)), Some(date!(2026 - 11 - 03)));
    vec![
        (
            date!(2018 - 03 - 01),
            "OHLC/1MIN/INDEX/NSE/INDIAVIX",
            30,
            None,
            1,
        ),
        (
            date!(2018 - 03 - 01),
            "OHLC/1MIN/INDEX/NSE/NIFTY",
            30,
            None,
            1,
        ),
        (
            date!(2018 - 03 - 02),
            "OHLC/1MIN/INDEX/NSE/NIFTY",
            30,
            None,
            1,
        ),
        (date!(2024 - 03 - 27), "OHLC/1MIN/EQUITY/NSE", 20, None, 3),
        (
            date!(2024 - 03 - 28),
            "OHLC/1MIN/INDEX/NSE/INDIAVIX",
            375,
            None,
            1,
        ),
        (
            date!(2024 - 03 - 28),
            "OHLC/1MIN/INDEX/BSE/SENSEX",
            375,
            None,
            1,
        ),
        (
            date!(2024 - 03 - 28),
            "OHLC/1MIN/CHAIN/BSE/SENSEX",
            375,
            march,
            204,
        ),
        (
            date!(2024 - 03 - 28),
            "OHLC/1MIN/FUTURES/BSE/SENSEX",
            375,
            None,
            1,
        ),
        (date!(2024 - 03 - 28), "OHLC/1MIN/EQUITY/NSE", 30, None, 3),
        (
            date!(2026 - 10 - 29),
            "OHLC/1MIN/INDEX/NSE/INDIAVIX",
            9,
            None,
            1,
        ),
        (
            date!(2026 - 10 - 29),
            "OHLC/1MIN/INDEX/NSE/NIFTY",
            10,
            None,
            1,
        ),
        (
            date!(2026 - 10 - 29),
            "OHLC/1MIN/CHAIN/NSE/NIFTY",
            10,
            november,
            12,
        ),
        (
            date!(2026 - 10 - 29),
            "OHLC/1MIN/FUTURES/NSE/NIFTY",
            10,
            None,
            2,
        ),
    ]
}

#[test]
fn the_candle_golden_holds_the_matrix_golden_then_one_day_record_per_candle_file() {
    let bytes = golden();
    let read = read_log(&bytes);
    assert_eq!(read.tail, Tail::Clean);
    assert_eq!(read.committed, bytes.len() as u64);
    let matrix = read_log(&matrix_golden()).registry;
    let mut want: Vec<String> = matrix.keys().map(|(_, key)| key.spelling()).collect();
    want.extend(candle_only_keys());
    let keys: Vec<String> = read.registry.keys().map(|(_, k)| k.spelling()).collect();
    assert_eq!(keys, want);
    let new_ids = candle_only_keys().len() as u32;
    assert_eq!(read.registry.assigned(), MATRIX_IDS + new_ids);
    assert_eq!(
        (read.records.key, read.records.day, read.records.attribute),
        ((MATRIX_IDS + new_ids) as u64, 21, 45)
    );
    let logged: Vec<Logged> = read.batches[MATRIX_DAYS..]
        .iter()
        .map(|batch| {
            let day = &batch.day;
            let known = candle_days()
                .into_iter()
                .find(|(_, source, ..)| *source == day.source)
                .map(|(_, source, ..)| source)
                .unwrap_or("not a fixture source");
            (day.date, known, day.frames, day.expiry_date, day.ids.len())
        })
        .collect();
    assert_eq!(logged, candle_days());
    for batch in &read.batches[MATRIX_DAYS..] {
        let day = &batch.day;
        assert!(batch.attributes.is_empty(), "{}", day.source);
        assert_eq!((day.duplicates, day.refused), (0, 0), "{}", day.source);
        assert!(
            !day.axis_untrusted && day.segments.len() == 1,
            "{}",
            day.source
        );
        let segment = &day.segments[0];
        assert_eq!(segment.name, format!("{}.bin.zst", day.date));
        assert_eq!(segment.frames, day.frames);
        assert!(segment.tickvault_rate.is_nan(), "{}", day.source);
    }
    let id = |spelling: &str| {
        keys.iter()
            .position(|k| k == spelling)
            .map(|at| at as u32 + 1)
    };
    assert_eq!(id("EQ:NSE:M&M"), Some(269));
    assert_eq!(id("IDX:BSE:SENSEX"), Some(246));
    assert_eq!(id("EQ:NSE:TCS"), Some(282));
    assert_eq!(id("OPT:BFO:SENSEX:2024-04-05:6750000:CE"), Some(283));
    assert_eq!(id("FUT:BFO:SENSEX:2024-04-26"), Some(485));
    let archived = Some((date!(2026 - 10 - 29), date!(2026 - 10 - 29)));
    assert_eq!(read.registry.days_seen(246), archived);
    assert_eq!(read.registry.days_seen(282), None);
}

#[test]
fn its_first_36325_bytes_are_the_matrix_golden_header_included() {
    let matrix = matrix_golden();
    assert_eq!(matrix.len(), MATRIX_BYTES);
    let bytes = golden();
    assert_eq!(bytes[..MATRIX_BYTES], matrix[..]);
}

#[test]
fn appending_to_the_matrix_golden_or_registering_from_scratch_reproduces_it_and_so_does_the_rebuild()
 {
    let bytes = golden();
    let copy = folder_with(&matrix_golden());
    let mut writer = RegistryWriter::open(copy.path()).unwrap();
    let appended = register_candles(&ohlc(), &mut writer).unwrap();
    drop(writer);
    assert_eq!(
        (appended.dates, appended.source_days, appended.new_keys),
        (5, 13, candle_only_keys().len() as u64)
    );
    assert_eq!(log_file(copy.path()), bytes);
    let archive = three_roots();
    let (fresh, _) = registered(archive.path());
    let mut writer = RegistryWriter::open(fresh.path()).unwrap();
    register_candles(&ohlc(), &mut writer).unwrap();
    drop(writer);
    let fresh = log_file(fresh.path());
    assert_eq!(fresh.len(), bytes.len());
    assert_eq!(fresh[..8], bytes[..8]);
    assert_eq!(fresh[16..], bytes[16..]);
    let folder = folder_with(&bytes);
    let rebuild = rebuild_check_with(archive.path(), Some(&ohlc()), folder.path());
    assert_eq!(
        (rebuild.difference, rebuild.source_days, rebuild.keys),
        (
            None,
            21,
            MATRIX_IDS as u64 + candle_only_keys().len() as u64
        )
    );
}

#[test]
fn the_rebuild_names_a_candle_batch_it_cannot_derive_again() {
    let archive = three_roots();
    let folder = folder_with(&golden());
    let first = (
        Some(date!(2018 - 03 - 01)),
        Some("OHLC/1MIN/INDEX/NSE/INDIAVIX"),
    );
    let without = rebuild_check_with(archive.path(), None, folder.path());
    let other = tempfile::tempdir().unwrap();
    let elsewhere = rebuild_check_with(archive.path(), Some(other.path()), folder.path());
    for (rebuild, detail) in [
        (without, "no candle root is given"),
        (
            elsewhere,
            "the candle files have no OHLC/1MIN/INDEX/NSE/INDIAVIX file",
        ),
    ] {
        assert_eq!(
            (rebuild.source_days, rebuild.keys),
            (MATRIX_DAYS as u64, 281)
        );
        let difference = rebuild.difference.unwrap();
        assert_eq!((difference.date, difference.source.as_deref()), first);
        assert!(difference.detail.contains(detail), "{}", difference.detail);
    }
}

#[test]
fn the_previous_releases_reader_and_writer_read_the_candle_golden_and_add_nothing() {
    let bytes = golden();
    let records = walk(&bytes);
    assert_eq!(records.last().unwrap().end, bytes.len());
    for record in &records {
        assert!((1..=3).contains(&record.kind), "{}", record.offset);
        if record.kind == 1 {
            let kind_of_security = bytes[record.end - 5];
            assert!((1..=6).contains(&kind_of_security), "{}", record.offset);
        }
    }
    let read = read_log(&bytes);
    assert_eq!(
        (read.tail, read.committed),
        (Tail::Clean, bytes.len() as u64)
    );
    let folder = folder_with(&bytes);
    let mut writer = RegistryWriter::open(folder.path()).unwrap();
    assert_eq!(writer.opened().truncated_bytes, 0);
    assert_eq!(writer.registry().assigned(), read.registry.assigned());
    let archive = three_roots();
    let again = register_archive(archive.path(), &mut writer).unwrap();
    drop(writer);
    assert_eq!(
        (again.source_days, again.new_keys, again.already_registered),
        (0, 0, MATRIX_DAYS as u64)
    );
    assert_eq!(log_file(folder.path()), bytes);
    let rebuild = rebuild_check(archive.path(), folder.path());
    assert_eq!(
        (rebuild.source_days, rebuild.keys),
        (MATRIX_DAYS as u64, 281)
    );
    let difference = rebuild.difference.unwrap();
    assert_eq!(
        difference.source.as_deref(),
        Some("OHLC/1MIN/INDEX/NSE/INDIAVIX")
    );
}

#[test]
fn a_torn_candle_batch_goes_back_to_the_batch_before_it_and_registers_again() {
    let bytes = golden();
    let ends: Vec<usize> = walk(&bytes)
        .into_iter()
        .filter(|record| record.offset >= MATRIX_BYTES && record.kind == 2)
        .map(|record| record.end)
        .collect();
    assert_eq!(ends.len(), 13);
    for (cut, kept) in [
        (MATRIX_BYTES + 9, MATRIX_BYTES),
        (ends[0] + 3, ends[0]),
        (ends[5] + 20, ends[5]),
        (ends[6] - 1, ends[5]),
        (bytes.len() - 1, ends[11]),
    ] {
        let folder = folder_with(&bytes[..cut]);
        let mut writer = RegistryWriter::open(folder.path()).unwrap();
        assert_eq!(
            writer.opened().truncated_bytes,
            (cut - kept) as u64,
            "{cut}"
        );
        register_candles(&ohlc(), &mut writer).unwrap();
        drop(writer);
        assert_eq!(log_file(folder.path()), bytes, "{cut}");
    }
}
