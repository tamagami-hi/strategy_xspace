use super::*;
use crate::archive::support::fixtures;
use crate::candles::support::{candle_fixtures, ohlc};
use crate::registry::candle_keys::STOCK_OPTION;
use crate::registry::key::Key;
use crate::registry::log::{LOG_FILE, read_log};
use crate::registry::support::log_file;
use crate::registry::table::Registry;
use crate::scan::candles::list_candle_sources;
use std::fs;
use tempfile::TempDir;
use time::macros::date;

fn matrix_golden() -> Vec<u8> {
    fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap()
}

fn on_the_matrix_golden() -> TempDir {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join(LOG_FILE), matrix_golden()).unwrap();
    folder
}

fn registered_over(folder: &Path, root: &Path) -> CandleRegistration {
    let mut writer = RegistryWriter::open(folder).unwrap();
    register_candles(root, &mut writer).unwrap()
}

fn read(folder: &Path) -> Registry {
    read_log(&log_file(folder)).registry
}

fn id(registry: &Registry, spelling: &str) -> Option<u32> {
    let found = registry.keys().find(|(_, key)| key.spelling() == spelling);
    found.map(|(id, _)| id)
}

#[test]
fn a_contract_in_the_archive_and_the_candle_files_keeps_its_one_id() {
    let before = read_log(&matrix_golden()).registry;
    let folder = on_the_matrix_golden();
    let registration = registered_over(folder.path(), &candle_fixtures().join("SIDS"));
    let after = read(folder.path());
    for spelling in [
        "EQ:NSE:M&M",
        "FUT:NFO:M&M:2026-11-24",
        "FUT:NFO:NIFTY:2026-11-24",
        "IDX:NSE:NIFTY",
        "IDX:NSE:INDIAVIX",
    ] {
        let kept = id(&before, spelling);
        assert!(kept.is_some(), "{spelling}");
        assert_eq!(id(&after, spelling), kept, "{spelling}");
    }
    assert_eq!(id(&after, "FUT:NFO:M&M:2026-11-24"), Some(270));
    let ids = |source: &str| -> Vec<u32> {
        let mut days = after.source_days(source);
        let (date, ids) = days.next().unwrap();
        assert_eq!(date, date!(2026 - 10 - 29));
        ids.to_vec()
    };
    assert_eq!(ids("OHLC/1MIN/FUTURES/NSE/M_M"), [270, 289]);
    assert_eq!(ids("STOCKS")[..2], [269, 270]);
    assert_eq!(registration.source_days, 5);
}

#[test]
fn a_contract_only_in_the_candle_files_takes_the_next_id_under_its_key() {
    let folder = on_the_matrix_golden();
    let registration = registered_over(folder.path(), &candle_fixtures().join("SIDS"));
    let after = read(folder.path());
    let added: Vec<(u32, String)> = after
        .keys()
        .filter(|(id, _)| *id > 281)
        .map(|(id, key)| (id, key.spelling()))
        .collect();
    let mut want = vec!["EQ:NSE:INFY".to_string()];
    for strike in [145_000, 150_000, 155_000] {
        for side in ["CE", "PE"] {
            want.push(format!("OPT:NFO:INFY:2026-11-24:{strike}:{side}"));
        }
    }
    want.extend(
        [
            "FUT:NFO:M&M:2027-02-23",
            "FUT:BFO:INFY:2026-11-26",
            "OPT:NFO:NIFTY:2026-11-10:2420000:CE",
            "OPT:NFO:NIFTY:2026-11-10:2420000:PE",
        ]
        .map(String::from),
    );
    let want: Vec<(u32, String)> = (282..).zip(want).collect();
    assert_eq!(added, want);
    assert_eq!(registration.new_keys, 11);
    assert_eq!(after.assigned(), 292);
    assert_eq!(
        after.key(283),
        Some(&Key::StockOption {
            symbol: "INFY".into(),
            expiry: date!(2026 - 11 - 24),
            strike_paise: 145_000,
            side: crate::archive::chain::columns::Side::Call,
        })
    );
    assert_eq!(
        after.key(290),
        Some(&Key::StockFuture {
            symbol: "INFY".into(),
            expiry: date!(2026 - 11 - 26),
            exchange: crate::exchange::Exchange::Bse,
        })
    );
    assert_eq!(
        after.key(289),
        Some(&Key::StockFuture {
            symbol: "M&M".into(),
            expiry: date!(2027 - 02 - 23),
            exchange: crate::exchange::Exchange::Nse,
        })
    );
}

#[test]
fn files_with_no_key_are_left_out_by_source_and_registered_by_no_one() {
    let folder = on_the_matrix_golden();
    let registration = registered_over(folder.path(), &candle_fixtures().join("SIDS"));
    let registered: Vec<String> = registration.registered.iter().map(candle_source).collect();
    assert_eq!(
        registered,
        [
            "OHLC/1MIN/CHAIN/NSE/INFY",
            "OHLC/1MIN/FUTURES/NSE/M_M",
            "OHLC/1MIN/FUTURES/BSE/INFY",
            "OHLC/1MIN/EQUITY/NSE",
            "OHLC/1MIN/FNO/NSE/NIFTY",
        ]
    );
    let left_out: Vec<(&str, &str, u64)> = registration
        .left_out
        .iter()
        .map(|(source, left)| (source.as_str(), left.reason.as_str(), left.days))
        .collect();
    assert_eq!(
        left_out,
        [
            ("OHLC/1MIN/CHAIN/NSE/M_M", STOCK_OPTION, 1),
            ("OHLC/1MIN/FNO/NSE/M_M", STOCK_OPTION, 1),
            (
                "OHLC/1MIN/FUTURES/NSE/NIFTYNXT50",
                "the classifier has no index row for NIFTYNXT50",
                1
            ),
        ]
    );
    assert!(registration.refused.is_empty());
    let after = read(folder.path());
    let day = date!(2026 - 10 - 29);
    for source in registration.left_out.keys() {
        assert!(!after.is_registered(day, source), "{source}");
    }
}

#[test]
fn one_contract_at_two_timeframes_has_one_id() {
    let folder = tempfile::tempdir().unwrap();
    let root = candle_fixtures().join("RUN_5M");
    let registration = registered_over(folder.path(), &root);
    assert_eq!((registration.dates, registration.source_days), (2, 4));
    let after = read(folder.path());
    let five = after
        .source_days("OHLC/5MIN/CHAIN/NSE/NIFTY")
        .collect::<Vec<_>>();
    let one = after
        .source_days("OHLC/1MIN/CHAIN/NSE/NIFTY")
        .collect::<Vec<_>>();
    assert_eq!(
        (five.len(), one.len(), five[0].0, one[0].0),
        (1, 1, date!(2026 - 07 - 24), date!(2026 - 07 - 27))
    );
    assert_eq!(five[0].1, one[0].1);
    assert_eq!(registration.new_keys, after.assigned() as u64);
    assert_eq!(after.assigned() as usize, five[0].1.len());
}

#[test]
fn the_ohlc_root_registers_once_counts_what_it_skips_and_a_second_pass_adds_nothing() {
    let folder = on_the_matrix_golden();
    let first = registered_over(folder.path(), &ohlc());
    assert!(first.root_found);
    assert_eq!((first.dates, first.source_days), (5, 13));
    let skipped: Vec<(String, u64)> = first
        .skipped
        .iter()
        .map(|(skip, count)| (format!("{skip:?}"), *count))
        .collect();
    assert_eq!(
        skipped.iter().map(|(_, n)| n).sum::<u64>(),
        4,
        "{skipped:?}"
    );
    assert_eq!(first.left_out.len(), 1);
    let nifty100 = &first.left_out["OHLC/1MIN/INDEX/NSE/NIFTY100"];
    assert_eq!(
        (nifty100.days, nifty100.first, nifty100.last),
        (1, date!(2024 - 03 - 28), date!(2024 - 03 - 28))
    );
    let bytes = log_file(folder.path());
    let second = registered_over(folder.path(), &ohlc());
    assert_eq!(
        (
            second.source_days,
            second.new_keys,
            second.already_registered
        ),
        (0, 0, 13)
    );
    assert_eq!(second.left_out.len(), 1);
    assert_eq!(log_file(folder.path()), bytes);
}

#[test]
fn a_missing_root_registers_nothing_and_says_so() {
    let folder = on_the_matrix_golden();
    let missing = folder.path().join("no-candles");
    let registration = registered_over(folder.path(), &missing);
    assert_eq!(registration, CandleRegistration::default());
    assert_eq!(log_file(folder.path()), matrix_golden());
}

#[test]
fn a_refused_file_is_named_and_the_rest_of_its_date_registers() {
    let root = tempfile::tempdir().unwrap();
    let chain = "1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst";
    let spot = "1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst";
    for (from, relative) in [
        (candle_fixtures().join("broken/torn_tail"), chain),
        (ohlc(), spot),
    ] {
        let target = root.path().join(relative);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::copy(from.join(relative), target).unwrap();
    }
    let folder = tempfile::tempdir().unwrap();
    let registration = registered_over(folder.path(), root.path());
    assert_eq!(registration.refused.len(), 1);
    assert_eq!(
        candle_source(&registration.refused[0].place),
        "OHLC/1MIN/CHAIN/NSE/NIFTY"
    );
    assert_eq!(registration.source_days, 1);
    assert_eq!(id(&read(folder.path()), "IDX:NSE:NIFTY"), Some(1));
}

#[test]
fn a_listing_walks_every_timeframe_and_counts_a_stray_entry() {
    let root = tempfile::tempdir().unwrap();
    for relative in [
        "1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst",
        "15MIN/EQUITY/NSE/2026/2026-10-29.bin.zst",
        "1DAY/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst",
    ] {
        let target = root.path().join(relative);
        fs::create_dir_all(target.parent().unwrap()).unwrap();
        fs::write(target, b"").unwrap();
    }
    fs::write(root.path().join("1MIN/INDEX/NSE/stray.txt"), b"").unwrap();
    fs::create_dir_all(root.path().join("1MIN/EQUITY/NSE/2026/inner")).unwrap();
    fs::write(root.path().join("1MIN/EQUITY/NSE/notes"), b"").unwrap();
    let listing = list_candle_sources(root.path());
    let places: Vec<String> = listing
        .by_date
        .values()
        .flatten()
        .map(candle_source)
        .collect();
    assert_eq!(
        places,
        ["OHLC/1MIN/INDEX/NSE/NIFTY", "OHLC/15MIN/EQUITY/NSE"]
    );
    assert_eq!(listing.skipped.values().sum::<u64>(), 3);
    assert!(listing.unreadable.is_empty());
}
