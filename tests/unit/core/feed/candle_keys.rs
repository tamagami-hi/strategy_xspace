use super::*;
use crate::candles::read::read_chain;
use crate::candles::support::{candle_fixtures, ohlc, place};
use std::collections::BTreeSet;
use time::macros::date;

const OVERLAP: Date = date!(2026 - 10 - 29);

fn files(root: &str) -> CandleFiles {
    CandleFiles {
        root: candle_fixtures().join(root),
    }
}

fn key(text: &str) -> InstrumentKey {
    InstrumentKey::parse(text).unwrap()
}

fn axis(root: &str, relative: &str) -> Vec<i64> {
    let day = read_chain(&candle_fixtures().join(root), &place(relative)).unwrap();
    day.reading.frames[0].strikes.clone()
}

fn options(kind: &str, venue: &str, name: &str, expiry: &str, strikes: &[i64]) -> BTreeSet<String> {
    strikes
        .iter()
        .flat_map(|strike| {
            ["CE", "PE"].map(|side| format!("{kind}:{venue}:{name}:{expiry}:{strike}:{side}"))
        })
        .collect()
}

fn texts(keys: &BTreeSet<InstrumentKey>) -> BTreeSet<String> {
    keys.iter().map(ToString::to_string).collect()
}

#[test]
fn an_index_day_lists_its_spot_its_futures_and_both_sides_of_every_strike() {
    let listed = files("OHLC")
        .listed_keys("NIFTY", Asked::Day(OVERLAP), &|_| false)
        .unwrap();
    let strikes = axis("OHLC", "1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst");
    let mut expected = options("OPT", "NFO", "NIFTY", "2026-11-03", &strikes);
    expected.insert("IDX:NSE:NIFTY".to_string());
    let futures: BTreeSet<String> = texts(&listed)
        .into_iter()
        .filter(|text| text.starts_with("FUT:"))
        .collect();
    assert!(futures.contains("FUT:NFO:NIFTY:2026-12-29"), "{futures:?}");
    expected.extend(futures);
    assert_eq!(texts(&listed), expected);
}

#[test]
fn a_stock_s_spot_is_listed_only_when_its_day_lists_it_and_its_options_are_sopt() {
    let root = files("SIDS");
    let unread = root
        .listed_keys("M&M", Asked::Day(OVERLAP), &|_| false)
        .unwrap();
    assert!(!unread.contains(&key("EQ:NSE:M&M")));
    let read = root
        .listed_keys("M&M", Asked::Day(OVERLAP), &|_| true)
        .unwrap();
    assert!(read.contains(&key("EQ:NSE:M&M")));
    assert!(read.iter().any(|key| key.kind() == Kind::Sopt));
    assert!(read.iter().any(|key| key.kind() == Kind::Sfut));
    assert!(
        read.iter()
            .all(|key| key.kind() != Kind::Opt && key.kind() != Kind::Fut)
    );
}

#[test]
fn an_expiry_alone_unites_the_strikes_of_its_run_of_days() {
    let run = files("RUN");
    let listed = run
        .listed_keys("NIFTY", Asked::Expiry(date!(2026 - 08 - 04)), &|_| true)
        .unwrap();
    let mut strikes = BTreeSet::new();
    for day in ["2026-07-29", "2026-07-30", "2026-07-31"] {
        strikes.extend(axis(
            "RUN",
            &format!("1MIN/CHAIN/NSE/NIFTY/2026/{day}.bin.zst"),
        ));
    }
    let strikes: Vec<i64> = strikes.into_iter().collect();
    assert_eq!(
        texts(&listed),
        options("OPT", "NFO", "NIFTY", "2026-08-04", &strikes)
    );
    let earlier = run
        .listed_keys("NIFTY", Asked::Expiry(date!(2026 - 07 - 28)), &|_| true)
        .unwrap();
    let mut strikes = BTreeSet::new();
    for day in ["2026-07-27", "2026-07-28"] {
        strikes.extend(axis(
            "RUN",
            &format!("1MIN/CHAIN/NSE/NIFTY/2026/{day}.bin.zst"),
        ));
    }
    let strikes: Vec<i64> = strikes.into_iter().collect();
    assert_eq!(
        texts(&earlier),
        options("OPT", "NFO", "NIFTY", "2026-07-28", &strikes)
    );
}

#[test]
fn an_expiry_with_no_chain_within_a_hundred_days_lists_nothing() {
    let listed = files("RUN")
        .listed_keys("NIFTY", Asked::Expiry(date!(2027 - 06 - 30)), &|_| true)
        .unwrap();
    assert!(listed.is_empty());
}

#[test]
fn a_key_is_held_when_a_file_on_or_before_its_expiry_lists_it() {
    let ohlc_files = CandleFiles { root: ohlc() };
    let strikes = axis("OHLC", "1MIN/CHAIN/BSE/SENSEX/2024/2024-03-28.bin.zst");
    let option = format!("OPT:BFO:SENSEX:2024-04-05:{}:PE", strikes[0]);
    assert!(ohlc_files.holds_key(&key(&option), false).unwrap());
    assert!(ohlc_files.holds_key(&key("IDX:NSE:NIFTY"), false).unwrap());
    assert!(
        ohlc_files
            .holds_key(&key("FUT:NFO:NIFTY:2026-12-29"), false)
            .unwrap()
    );
    let off_axis = format!("OPT:BFO:SENSEX:2024-04-05:{}:PE", strikes[0] + 1);
    assert!(!ohlc_files.holds_key(&key(&off_axis), false).unwrap());
    assert!(
        !ohlc_files
            .holds_key(&key("OPT:BFO:SENSEX:2024-04-12:7300000:CE"), false)
            .unwrap()
    );
    assert!(
        !ohlc_files
            .holds_key(&key("FUT:NFO:NIFTY:2027-06-29"), false)
            .unwrap()
    );
    assert!(!ohlc_files.holds_key(&key("EQ:NSE:TCS"), false).unwrap());
    assert!(ohlc_files.holds_key(&key("EQ:NSE:TCS"), true).unwrap());
    assert!(
        !ohlc_files
            .holds_key(&key("IDX:NSE:BANKNIFTY"), false)
            .unwrap()
    );
}

#[test]
fn a_key_is_looked_for_on_its_own_exchange() {
    let root = files("SIDS");
    let listed = crate::candles::read::candle_header(
        &candle_fixtures().join("SIDS"),
        &place("1MIN/FUTURES/BSE/INFY/2026/2026-10-29.bin.zst"),
    )
    .unwrap();
    let expiry = listed.instruments[0].expiry.unwrap();
    let on = |venue: &str| key(&format!("SFUT:{venue}:INFY:{expiry}"));
    assert!(root.holds_key(&on("BFO"), true).unwrap());
    assert!(!root.holds_key(&on("NFO"), true).unwrap());
    let ohlc_files = CandleFiles { root: ohlc() };
    assert!(!ohlc_files.holds_key(&key("IDX:BSE:NIFTY"), true).unwrap());
    assert!(!ohlc_files.holds_key(&key("EQ:BSE:TCS"), true).unwrap());
}

#[test]
fn a_day_s_own_file_says_whether_it_lists_a_stock() {
    let root = files("OHLC");
    let day = date!(2024 - 03 - 28);
    assert!(root.lists_stock("M&M", day).unwrap());
    assert!(!root.lists_stock("NOSUCH", day).unwrap());
    assert!(!root.lists_stock("NIFTY", day).unwrap());
    assert!(!root.lists_stock("M&M", date!(2024 - 03 - 30)).unwrap());
}
