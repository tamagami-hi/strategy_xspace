use super::*;
use crate::archive::support::fixtures;
use crate::candles::support::{candle_fixtures, ohlc, place};
use crate::exchange::Exchange;
use crate::registry::candle_instruments::{Holder, derivative_keys};
use crate::registry::key::SecurityKind;
use crate::registry::log::read_log;
use crate::scan::candles::{is_candle_source, place_of};
use std::fs;
use std::path::PathBuf;
use time::macros::date;

fn spelled(found: Result<(Vec<Key>, DayRecord), LeftOut>) -> Result<Vec<String>, LeftOut> {
    found.map(|(keys, _)| keys.iter().map(Key::spelling).collect())
}

fn keys_in(root: &Path, relative: &str) -> Result<Vec<String>, LeftOut> {
    let mut stocks = StockEvidence::new(root);
    spelled(candle_keys(root, &place(relative), &mut stocks))
}

fn sids() -> PathBuf {
    candle_fixtures().join("SIDS")
}

fn copied(from: &Path, relative: &str, into: &Path, as_relative: &str) {
    let target = into.join(as_relative);
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::copy(from.join(relative), target).unwrap();
}

#[test]
fn a_source_names_its_timeframe_segment_exchange_and_folder_and_reads_back_as_its_place() {
    for (relative, source) in [
        (
            "1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst",
            "OHLC/1MIN/INDEX/NSE/NIFTY",
        ),
        (
            "5MIN/CHAIN/BSE/SENSEX/2024/2024-03-28.bin.zst",
            "OHLC/5MIN/CHAIN/BSE/SENSEX",
        ),
        (
            "1MIN/EQUITY/NSE/2024/2024-03-27.bin.zst",
            "OHLC/1MIN/EQUITY/NSE",
        ),
        (
            "240MIN/FNO/NSE/M_M/2026/2026-10-29.bin.zst",
            "OHLC/240MIN/FNO/NSE/M_M",
        ),
    ] {
        let found = place(relative);
        assert_eq!(candle_source(&found), source);
        assert!(is_candle_source(source));
        assert_eq!(place_of(source, found.date), Some(found));
    }
    let day = date!(2026 - 10 - 29);
    for source in [
        "INDICES/NIFTY",
        "STOCKS",
        "INDICES_FnO",
        "OHLCX/1MIN",
        "OHLC",
    ] {
        assert!(!is_candle_source(source), "{source}");
        assert_eq!(place_of(source, day), None, "{source}");
    }
    for source in [
        "OHLC/1DAY/INDEX/NSE/NIFTY",
        "OHLC/1MIN/INDEX/NSE",
        "OHLC/1MIN/EQUITY/NSE/M_M",
        "OHLC/1MIN/INDEX/MCX/NIFTY",
        "OHLC/1MIN/INDEX/NSE/NIFTY/2026",
    ] {
        assert_eq!(place_of(source, day), None, "{source}");
    }
}

#[test]
fn an_index_file_is_its_spot_and_india_vix_is_the_vix() {
    let root = ohlc();
    let spot = "1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst";
    assert_eq!(keys_in(&root, spot).unwrap(), ["IDX:NSE:NIFTY"]);
    let vix = "1MIN/INDEX/NSE/INDIAVIX/2024/2024-03-28.bin.zst";
    assert_eq!(keys_in(&root, vix).unwrap(), ["IDX:NSE:INDIAVIX"]);
    let bse = "1MIN/INDEX/BSE/SENSEX/2024/2024-03-28.bin.zst";
    assert_eq!(keys_in(&root, bse).unwrap(), ["IDX:BSE:SENSEX"]);
    let other = "1MIN/INDEX/NSE/NIFTY100/2024/2024-03-28.bin.zst";
    assert_eq!(
        keys_in(&root, other),
        Err(LeftOut::Unclassified("NIFTY100".into()))
    );
}

#[test]
fn a_chain_is_its_spot_the_vix_and_a_call_and_a_put_at_every_strike_of_its_axis() {
    let root = ohlc();
    let relative = "1MIN/CHAIN/BSE/SENSEX/2024/2024-03-28.bin.zst";
    let mut stocks = StockEvidence::new(&root);
    let (keys, day) = candle_keys(&root, &place(relative), &mut stocks).unwrap();
    let mut want = vec!["IDX:BSE:SENSEX".to_string(), "IDX:NSE:INDIAVIX".to_string()];
    for k in 0..=100_u64 {
        let strike = 6_750_000 + 10_000 * k;
        for side in ["CE", "PE"] {
            want.push(format!("OPT:BFO:SENSEX:2024-04-05:{strike}:{side}"));
        }
    }
    let spelled: Vec<String> = keys.iter().map(Key::spelling).collect();
    assert_eq!(spelled, want);
    assert_eq!(day.expiry_date, Some(date!(2024 - 04 - 05)));
    assert_eq!(day.source, "OHLC/1MIN/CHAIN/BSE/SENSEX");
    assert_eq!((day.frames, day.refused, day.duplicates), (375, 0, 0));
    assert_eq!(day.segments.len(), 1);
    let segment = &day.segments[0];
    assert_eq!(
        (
            segment.name.as_str(),
            segment.schema_version,
            segment.frames
        ),
        ("2024-03-28.bin.zst", 1, 375)
    );
    assert!(segment.tickvault_rate.is_nan());
    assert!(!day.axis_untrusted);
    assert!(day.ids.is_empty());
}

#[test]
fn a_stocks_chain_is_its_stock_the_vix_and_a_call_and_a_put_at_every_strike_of_its_axis() {
    let root = sids();
    let relative = "1MIN/CHAIN/NSE/INFY/2026/2026-10-29.bin.zst";
    let mut stocks = StockEvidence::new(&root);
    let (keys, day) = candle_keys(&root, &place(relative), &mut stocks).unwrap();
    let mut want = vec!["EQ:NSE:INFY".to_string(), "IDX:NSE:INDIAVIX".to_string()];
    for strike in [145_000, 150_000, 155_000] {
        for side in ["CE", "PE"] {
            want.push(format!("OPT:NFO:INFY:2026-11-24:{strike}:{side}"));
        }
    }
    let spelled: Vec<String> = keys.iter().map(Key::spelling).collect();
    assert_eq!(spelled, want);
    assert!(
        keys[2..]
            .iter()
            .all(|key| key.kind() == SecurityKind::StockOption)
    );
    assert_eq!(day.expiry_date, Some(date!(2026 - 11 - 24)));
    assert_eq!(day.source, "OHLC/1MIN/CHAIN/NSE/INFY");
    assert_eq!((day.frames, day.refused, day.duplicates), (3, 0, 0));
}

#[test]
fn a_stocks_chain_is_its_only_when_an_equity_header_of_the_day_lists_it() {
    let relative = "1MIN/CHAIN/NSE/INFY/2026/2026-10-29.bin.zst";
    let alone = tempfile::tempdir().unwrap();
    copied(&sids(), relative, alone.path(), relative);
    let left_out = Err(LeftOut::NoIndexChain("INFY".into()));
    assert_eq!(keys_in(alone.path(), relative), left_out);
    assert_eq!(LeftOut::NoIndexChain("INFY".into()).kind(), "unclassified");
    let bse = "1MIN/CHAIN/BSE/INFY/2026/2026-10-29.bin.zst";
    assert_eq!(
        keys_in(&sids(), bse),
        Err(LeftOut::NoIndexChain("INFY".into()))
    );
}

#[test]
fn a_stocks_chain_whose_options_the_previous_release_could_not_read_is_left_out_unopened() {
    let relative = "1MIN/CHAIN/NSE/M_M/2026/2026-10-29.bin.zst";
    assert_eq!(
        keys_in(&sids(), relative),
        Err(LeftOut::NoKey(STOCK_OPTION))
    );
    let unreadable = tempfile::tempdir().unwrap();
    let equity = "1MIN/EQUITY/NSE/2026/2026-10-29.bin.zst";
    copied(&sids(), equity, unreadable.path(), equity);
    assert_eq!(
        keys_in(unreadable.path(), relative),
        Err(LeftOut::NoKey(STOCK_OPTION))
    );
}

#[test]
fn index_futures_and_options_take_the_index_and_its_derivatives_exchange() {
    let nifty = "1MIN/FUTURES/NSE/NIFTY/2026/2026-10-29.bin.zst";
    assert_eq!(
        keys_in(&ohlc(), nifty).unwrap(),
        ["FUT:NFO:NIFTY:2026-11-24", "FUT:NFO:NIFTY:2026-12-29"]
    );
    let sensex = "1MIN/FUTURES/BSE/SENSEX/2024/2024-03-28.bin.zst";
    assert_eq!(
        keys_in(&ohlc(), sensex).unwrap(),
        ["FUT:BFO:SENSEX:2024-04-26"]
    );
    let fno = "1MIN/FNO/NSE/NIFTY/2026/2026-10-29.bin.zst";
    assert_eq!(
        keys_in(&sids(), fno).unwrap(),
        [
            "FUT:NFO:NIFTY:2026-11-24",
            "OPT:NFO:NIFTY:2026-11-10:2420000:CE",
            "OPT:NFO:NIFTY:2026-11-10:2420000:PE",
        ]
    );
    let next50 = "1MIN/FUTURES/NSE/NIFTYNXT50/2026/2026-10-29.bin.zst";
    assert_eq!(
        keys_in(&sids(), next50),
        Err(LeftOut::Unclassified("NIFTYNXT50".into()))
    );
}

#[test]
fn a_stocks_futures_are_its_only_when_an_equity_header_of_the_day_lists_it() {
    let root = sids();
    let futures = "1MIN/FUTURES/NSE/M_M/2026/2026-10-29.bin.zst";
    assert_eq!(
        keys_in(&root, futures).unwrap(),
        ["FUT:NFO:M&M:2026-11-24", "FUT:NFO:M&M:2027-02-23"]
    );
    let alone = tempfile::tempdir().unwrap();
    copied(&root, futures, alone.path(), futures);
    assert_eq!(
        keys_in(alone.path(), futures),
        Err(LeftOut::Unclassified("M_M".into()))
    );
    let equity = "1MIN/EQUITY/NSE/2026/2026-10-29.bin.zst";
    assert_eq!(
        keys_in(&root, equity).unwrap(),
        ["EQ:NSE:M&M", "EQ:NSE:INFY"]
    );
    let other_date = "1MIN/EQUITY/NSE/2026/2026-10-30.bin.zst";
    copied(&root, equity, alone.path(), other_date);
    assert_eq!(
        keys_in(alone.path(), futures),
        Err(LeftOut::Unclassified("M_M".into()))
    );
    copied(&root, equity, alone.path(), equity);
    assert_eq!(keys_in(alone.path(), futures).unwrap().len(), 2);
}

#[test]
fn a_stocks_futures_in_bses_folder_are_keyed_by_bse_when_an_equity_header_lists_it() {
    let root = sids();
    let futures = "1MIN/FUTURES/BSE/INFY/2026/2026-10-29.bin.zst";
    assert_eq!(
        keys_in(&root, futures).unwrap(),
        ["FUT:BFO:INFY:2026-11-26"]
    );
    let alone = tempfile::tempdir().unwrap();
    copied(&root, futures, alone.path(), futures);
    assert_eq!(
        keys_in(alone.path(), futures),
        Err(LeftOut::Unclassified("INFY".into()))
    );
}

#[test]
fn a_bse_stock_future_the_previous_release_could_not_read_has_no_key() {
    let mm = "1MIN/FUTURES/NSE/M_M/2026/2026-10-29.bin.zst";
    let header = crate::candles::read::candle_header(&sids(), &place(mm)).unwrap();
    let on = |exchange| derivative_keys(&header, &Holder::Stock("M&M".into(), exchange));
    assert_eq!(on(Exchange::Nse).unwrap().len(), 2);
    assert_eq!(on(Exchange::Bse), Err(LeftOut::NoKey(BSE_STOCK_FUTURE)));
}

#[test]
fn a_stock_option_the_previous_release_could_not_read_leaves_its_file_out_whole() {
    let relative = "1MIN/FNO/NSE/M_M/2026/2026-10-29.bin.zst";
    assert_eq!(
        keys_in(&sids(), relative),
        Err(LeftOut::NoKey(STOCK_OPTION))
    );
    assert_eq!(LeftOut::NoKey(STOCK_OPTION).kind(), "no_key");
}

#[test]
fn an_equity_file_lists_its_stocks_in_its_headers_order() {
    let root = ohlc();
    for relative in [
        "1MIN/EQUITY/NSE/2024/2024-03-27.bin.zst",
        "1MIN/EQUITY/NSE/2024/2024-03-28.bin.zst",
    ] {
        assert_eq!(
            keys_in(&root, relative).unwrap(),
            ["EQ:NSE:M&M", "EQ:NSE:RELIANCE", "EQ:NSE:TCS"]
        );
    }
}

#[test]
fn an_equity_files_be_sm_and_st_symbols_are_skipped_by_name_and_its_eq_stocks_kept() {
    let relative = "1MIN/EQUITY/NSE/2026/2026-10-29.bin.zst";
    let header = candle_header(&sids(), &place(relative)).unwrap();
    let series: Vec<&str> = header
        .instruments
        .iter()
        .filter_map(|item| item.symbol.rsplit_once('-').map(|(_, series)| series))
        .collect();
    assert_eq!(series, ["EQ", "BE", "EQ", "SM", "ST"]);
    let kept = ["EQ:NSE:M&M", "EQ:NSE:INFY"].map(String::from).to_vec();
    assert_eq!(keys_in(&sids(), relative), Ok(kept));
}

#[test]
fn a_file_at_the_other_exchanges_folder_or_a_vix_derivative_has_no_key() {
    let empty = tempfile::tempdir().unwrap();
    for (relative, reason) in [
        ("1MIN/EQUITY/BSE/2024/2024-03-28.bin.zst", OTHER_EXCHANGE),
        (
            "1MIN/INDEX/BSE/NIFTY/2026/2026-10-29.bin.zst",
            OTHER_EXCHANGE,
        ),
        (
            "1MIN/INDEX/BSE/INDIAVIX/2026/2026-10-29.bin.zst",
            OTHER_EXCHANGE,
        ),
        (
            "1MIN/FUTURES/NSE/INDIAVIX/2026/2026-10-29.bin.zst",
            VIX_DERIVATIVE,
        ),
        (
            "1MIN/CHAIN/NSE/SENSEX/2026/2026-10-29.bin.zst",
            OTHER_EXCHANGE,
        ),
    ] {
        let found = keys_in(empty.path(), relative);
        assert_eq!(found, Err(LeftOut::NoKey(reason)), "{relative}");
    }
}

#[test]
fn a_file_the_reader_refuses_is_left_out_as_refused_and_a_refused_frame_is_counted() {
    for (case, relative) in [
        ("torn_tail", "1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst"),
        (
            "candles_header_name",
            "1MIN/INDEX/NSE/NIFTY/2026/2026-10-29.bin.zst",
        ),
    ] {
        let root = candle_fixtures().join("broken").join(case);
        let found = keys_in(&root, relative);
        assert!(
            matches!(&found, Err(LeftOut::Refused(_))),
            "{case}: {found:?}"
        );
        assert_eq!(found.unwrap_err().kind(), "refused");
    }
    let root = candle_fixtures().join("broken/short_payload");
    let relative = place("1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst");
    let mut stocks = StockEvidence::new(&root);
    let (keys, day) = candle_keys(&root, &relative, &mut stocks).unwrap();
    assert_eq!(keys.len(), 2 + 5 * 2);
    assert_eq!((day.frames, day.refused), (9, 1));
    assert_eq!(day.segments[0].frames, 9);
}

#[test]
fn assigning_keeps_a_registered_id_and_numbers_a_new_key_after_the_last() {
    let bytes = fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap();
    let registry = read_log(&bytes).registry;
    let root = sids();
    let futures = place("1MIN/FUTURES/NSE/M_M/2026/2026-10-29.bin.zst");
    let mut stocks = StockEvidence::new(&root);
    let batch = derive_candle(&root, &futures, &registry, &mut stocks).unwrap();
    assert_eq!(batch.day.ids, [270, 282]);
    let added: Vec<(u32, String)> = batch
        .keys
        .iter()
        .map(|record| (record.id, record.key.spelling()))
        .collect();
    assert_eq!(added, [(282, "FUT:NFO:M&M:2027-02-23".to_string())]);
    assert!(batch.attributes.is_empty());
}
