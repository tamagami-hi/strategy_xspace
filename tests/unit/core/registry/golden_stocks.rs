use crate::archive::support::fixtures;
use crate::candles::support::{candle_fixtures, ohlc};
use crate::registry::candles::register_candles;
use crate::registry::handmade::{framed, walk};
use crate::registry::key::{Key, SecurityKind, is_stock_option_symbol};
use crate::registry::log::{LOG_FILE, Tail, read_log};
use crate::registry::rebuild::rebuild_check_with;
use crate::registry::support::{log_file, three_roots};
use crate::registry::writer::RegistryWriter;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const CANDLE_BYTES: usize = 61_684;
const CANDLE_IDS: u32 = 485;
const CANDLE_DAYS: usize = 21;
const STOCK_OPTION: u8 = 7;
const STOCK_FUTURE: u8 = 6;
const INDEX_FUTURE: u8 = 4;

fn golden() -> Vec<u8> {
    fs::read(fixtures().join("registry/registry.v1.stocks.log")).unwrap()
}

fn candle_golden() -> Vec<u8> {
    fs::read(fixtures().join("registry/registry.v1.candles.log")).unwrap()
}

fn folder_with(bytes: &[u8]) -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(LOG_FILE), bytes).unwrap();
    folder
}

fn sids() -> std::path::PathBuf {
    candle_fixtures().join("SIDS")
}

fn added_keys() -> Vec<String> {
    let mut keys = vec!["EQ:NSE:INFY".to_string()];
    for strike in [145_000, 150_000, 155_000] {
        for side in ["CE", "PE"] {
            keys.push(format!("OPT:NFO:INFY:2026-11-24:{strike}:{side}"));
        }
    }
    keys.extend(
        [
            "FUT:NFO:M&M:2027-02-23",
            "FUT:BFO:INFY:2026-11-26",
            "OPT:NFO:NIFTY:2026-11-10:2420000:CE",
            "OPT:NFO:NIFTY:2026-11-10:2420000:PE",
        ]
        .map(String::from),
    );
    keys
}

fn copy_tree(from: &Path, into: &Path) {
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = into.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            fs::create_dir_all(&target).unwrap();
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

fn refinement(body: &[u8]) -> Option<u8> {
    match body {
        [.., 3, STOCK_OPTION] => Some(STOCK_OPTION),
        [.., INDEX_FUTURE, STOCK_FUTURE] => Some(STOCK_FUTURE),
        _ => None,
    }
}

fn as_the_previous_release_reads(bytes: &[u8]) -> Vec<u8> {
    let mut out = bytes[..16].to_vec();
    for record in walk(bytes) {
        let body = &bytes[record.offset + 4..record.end - 4];
        let refined = record.kind == 1 && refinement(body).is_some();
        match refined {
            true => out.extend(framed(&body[..body.len() - 1])),
            false => out.extend_from_slice(&bytes[record.offset..record.end]),
        }
    }
    out
}

#[test]
fn the_stock_golden_holds_the_candle_golden_then_the_sids_day_with_infys_options() {
    let bytes = golden();
    let read = read_log(&bytes);
    assert_eq!(
        (read.tail, read.committed),
        (Tail::Clean, bytes.len() as u64)
    );
    let candles = read_log(&candle_golden()).registry;
    let mut want: Vec<String> = candles.keys().map(|(_, key)| key.spelling()).collect();
    want.extend(added_keys());
    let keys: Vec<String> = read.registry.keys().map(|(_, k)| k.spelling()).collect();
    assert_eq!(keys, want);
    assert_eq!(read.records.day, CANDLE_DAYS as u64 + 5);
    let sources: Vec<&str> = read.batches[read.batches.len() - 5..]
        .iter()
        .map(|batch| batch.day.source.as_str())
        .collect();
    assert_eq!(
        sources,
        [
            "OHLC/1MIN/CHAIN/NSE/INFY",
            "OHLC/1MIN/FUTURES/NSE/M_M",
            "OHLC/1MIN/FUTURES/BSE/INFY",
            "OHLC/1MIN/EQUITY/NSE",
            "OHLC/1MIN/FNO/NSE/NIFTY",
        ]
    );
    assert_eq!(
        read.registry.key(486).map(Key::kind),
        Some(SecurityKind::Stock)
    );
    for id in 487..=492 {
        let kind = read.registry.key(id).map(Key::kind);
        assert_eq!(kind, Some(SecurityKind::StockOption), "{id}");
    }
    assert_eq!(read.registry.days_seen(487), None);
}

#[test]
fn its_first_61684_bytes_are_the_candle_golden_header_included() {
    let candles = candle_golden();
    assert_eq!(candles.len(), CANDLE_BYTES);
    assert_eq!(golden()[..CANDLE_BYTES], candles[..]);
}

#[test]
fn appending_the_sids_day_reproduces_it_and_the_rebuild_over_both_candle_roots_agrees() {
    let bytes = golden();
    let copy = folder_with(&candle_golden());
    let mut writer = RegistryWriter::open(copy.path()).unwrap();
    let appended = register_candles(&sids(), &mut writer).unwrap();
    drop(writer);
    assert_eq!(
        (appended.dates, appended.source_days, appended.new_keys),
        (1, 5, added_keys().len() as u64)
    );
    assert_eq!(log_file(copy.path()), bytes);
    let both = tempfile::tempdir().unwrap();
    copy_tree(&ohlc(), both.path());
    copy_tree(&sids(), both.path());
    let archive = three_roots();
    let folder = folder_with(&bytes);
    let rebuild = rebuild_check_with(archive.path(), Some(both.path()), folder.path());
    assert_eq!(
        (rebuild.difference, rebuild.source_days, rebuild.keys),
        (
            None,
            CANDLE_DAYS as u64 + 5,
            (CANDLE_IDS as usize + added_keys().len()) as u64
        )
    );
}

#[test]
fn the_previous_release_reads_every_record_a_stock_option_and_a_bse_future_as_an_index_s() {
    let bytes = golden();
    let records = walk(&bytes);
    assert_eq!(records.last().unwrap().end, bytes.len());
    let mut refined = Vec::new();
    for record in records.iter().filter(|record| record.kind == 1) {
        let body = &bytes[record.offset + 4..record.end - 4];
        let stored = match refinement(body) {
            Some(marker) => {
                refined.push(marker);
                body[body.len() - 2]
            }
            None => body[body.len() - 1],
        };
        assert!((1..=6).contains(&stored), "{}", record.offset);
    }
    let options = refined.iter().filter(|m| **m == STOCK_OPTION).count();
    assert_eq!((options, refined.len()), (6, 7));
    let seen = as_the_previous_release_reads(&bytes);
    let read = read_log(&seen);
    assert_eq!(
        (read.tail, read.committed),
        (Tail::Clean, seen.len() as u64)
    );
    let now = read_log(&bytes).registry;
    for (id, key) in read.registry.keys() {
        let ours = now.key(id).unwrap();
        assert_eq!(key.spelling(), ours.spelling(), "{id}");
        if ours.kind() == SecurityKind::StockOption {
            assert_eq!(key.kind(), SecurityKind::IndexOption, "{id}");
            assert!(is_stock_option_symbol(key.symbol()), "{id}");
        }
        if ours.off_its_stocks_exchange() {
            assert_eq!(key.kind(), SecurityKind::IndexFuture, "{id}");
        }
    }
}

#[test]
fn a_torn_stock_batch_goes_back_to_the_candle_golden_and_registers_again() {
    let bytes = golden();
    let ends: Vec<usize> = walk(&bytes)
        .into_iter()
        .filter(|record| record.offset >= CANDLE_BYTES && record.kind == 2)
        .map(|record| record.end)
        .collect();
    assert_eq!(ends.len(), 5);
    for cut in [CANDLE_BYTES + 9, ends[0] - 1, ends[1] + 7, bytes.len() - 1] {
        let folder = folder_with(&bytes[..cut]);
        let mut writer = RegistryWriter::open(folder.path()).unwrap();
        let kept = ends.iter().copied().filter(|end| *end <= cut).max();
        let kept = kept.unwrap_or(CANDLE_BYTES);
        assert_eq!(
            writer.opened().truncated_bytes,
            (cut - kept) as u64,
            "{cut}"
        );
        register_candles(&sids(), &mut writer).unwrap();
        drop(writer);
        assert_eq!(log_file(folder.path()), bytes, "{cut}");
    }
}
