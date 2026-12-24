use super::*;
use crate::candles::support::ohlc;
use std::os::unix::fs::symlink;
use time::macros::date;

fn day(date: Date, spot: bool, chain: bool, vix: bool) -> CandleDate {
    CandleDate {
        date,
        spot,
        chain,
        vix,
        futures: false,
    }
}

fn with_futures(date: Date, spot: bool, chain: bool) -> CandleDate {
    CandleDate {
        futures: true,
        ..day(date, spot, chain, false)
    }
}

fn touch(root: &Path, folder: &str, days: &[&str]) {
    let year = root.join(folder).join(&days[0][..4]);
    fs::create_dir_all(&year).unwrap();
    for day in days {
        fs::write(year.join(format!("{day}.bin.zst")), b"").unwrap();
    }
}

#[test]
fn an_index_lists_its_spot_chain_and_vix_days_from_their_names_and_marks_its_futures() {
    let futures = |date| CandleDate {
        futures: true,
        ..day(date, true, true, true)
    };
    let nifty = index_days(&ohlc(), "NIFTY").unwrap();
    assert_eq!(
        nifty.days,
        vec![
            day(date!(2018 - 03 - 01), true, false, true),
            day(date!(2018 - 03 - 02), true, false, false),
            futures(date!(2026 - 10 - 29)),
        ]
    );
    let sensex = index_days(&ohlc(), "SENSEX").unwrap();
    assert_eq!(sensex.days, vec![futures(date!(2024 - 03 - 28))]);
    assert!(sensex.skipped.is_empty() && sensex.unreadable.is_empty());
}

#[test]
fn partial_misnamed_and_wrong_year_files_are_skipped_and_counted() {
    let nifty = index_days(&ohlc(), "NIFTY").unwrap();
    let skipped: Vec<(&str, u64)> = nifty.skipped.iter().map(|(s, n)| (s.name(), *n)).collect();
    assert_eq!(
        skipped,
        vec![("partial", 1), ("wrong_year", 1), ("misnamed", 2)]
    );
    let dates: Vec<Date> = nifty.days.iter().map(|d| d.date).collect();
    assert!(!dates.contains(&date!(2026 - 10 - 30)));
    assert!(!dates.contains(&date!(2026 - 10 - 28)));
}

#[test]
fn a_stock_lists_the_equity_days() {
    let stock = stock_days(&ohlc(), "M&M").unwrap();
    assert_eq!(
        stock.days,
        vec![
            day(date!(2024 - 03 - 27), true, false, false),
            day(date!(2024 - 03 - 28), true, false, false),
        ]
    );
}

#[test]
fn a_stock_s_chain_folder_marks_its_chain_days_and_adds_its_own() {
    let copy = tempfile::tempdir().unwrap();
    let equity = copy.path().join("1MIN/EQUITY/NSE/2024");
    std::fs::create_dir_all(&equity).unwrap();
    for day in ["2024-03-27", "2024-03-28"] {
        std::fs::write(equity.join(format!("{day}.bin.zst")), b"").unwrap();
    }
    let chain = copy.path().join("1MIN/CHAIN/NSE/M_M/2024");
    std::fs::create_dir_all(&chain).unwrap();
    for day in ["2024-03-28", "2024-04-01"] {
        std::fs::write(chain.join(format!("{day}.bin.zst")), b"").unwrap();
    }
    let stock = stock_days(copy.path(), "M&M").unwrap();
    assert_eq!(
        stock.days,
        vec![
            day(date!(2024 - 03 - 27), true, false, false),
            day(date!(2024 - 03 - 28), true, true, false),
            day(date!(2024 - 04 - 01), false, true, false),
        ]
    );
    let equity_only = equity_days(copy.path(), Exchange::Nse);
    let dates: Vec<Date> = equity_only.days.iter().map(|found| found.date).collect();
    assert_eq!(dates, vec![date!(2024 - 03 - 27), date!(2024 - 03 - 28)]);
}

#[test]
fn a_stock_s_futures_folders_on_either_exchange_mark_their_days_and_add_their_own() {
    let copy = tempfile::tempdir().unwrap();
    touch(
        copy.path(),
        "1MIN/EQUITY/NSE",
        &["2024-03-27", "2024-03-28"],
    );
    touch(
        copy.path(),
        "1MIN/FUTURES/NSE/M_M",
        &["2024-03-28", "2024-04-01"],
    );
    touch(
        copy.path(),
        "1MIN/FUTURES/BSE/M_M",
        &["2024-04-01", "2024-04-02"],
    );
    touch(copy.path(), "1MIN/FUTURES/BSE/AXISBANK", &["2024-04-03"]);
    let stock = stock_days(copy.path(), "M&M").unwrap();
    assert_eq!(
        stock.days,
        vec![
            day(date!(2024 - 03 - 27), true, false, false),
            with_futures(date!(2024 - 03 - 28), true, false),
            with_futures(date!(2024 - 04 - 01), false, false),
            with_futures(date!(2024 - 04 - 02), false, false),
        ]
    );
    let bse_only = stock_days(copy.path(), "AXISBANK").unwrap();
    assert_eq!(
        bse_only.days,
        vec![
            day(date!(2024 - 03 - 27), true, false, false),
            day(date!(2024 - 03 - 28), true, false, false),
            with_futures(date!(2024 - 04 - 03), false, false),
        ]
    );
}

#[test]
fn an_unclassified_name_gets_no_days_and_says_why() {
    let error = index_days(&ohlc(), "NIFTY100").unwrap_err();
    assert_eq!(
        error.to_string(),
        "NIFTY100 has no exchange classified, so no candle folder is read"
    );
}

#[test]
fn an_index_without_files_has_no_days() {
    assert_eq!(
        index_days(&ohlc(), "BANKNIFTY").unwrap(),
        Calendar::default()
    );
}

#[test]
fn an_unreadable_folder_is_named_and_its_days_are_missing() {
    let root = tempfile::tempdir().unwrap();
    let chain = root.path().join("1MIN/CHAIN/NSE/NIFTY");
    let spot = root.path().join("1MIN/INDEX/NSE/NIFTY/2026");
    fs::create_dir_all(chain.parent().unwrap()).unwrap();
    symlink(&chain, &chain).unwrap();
    fs::create_dir_all(&spot).unwrap();
    fs::write(spot.join("2026-10-29.bin.zst"), b"").unwrap();
    let found = index_days(root.path(), "NIFTY").unwrap();
    assert_eq!(
        found.unreadable,
        vec![PathBuf::from("1MIN/CHAIN/NSE/NIFTY")]
    );
    assert_eq!(
        found.days,
        vec![day(date!(2026 - 10 - 29), true, false, false)]
    );
}

#[test]
fn a_chain_day_names_the_expiry_its_header_holds_and_a_day_without_a_readable_chain_none() {
    let root = tempfile::tempdir().unwrap();
    let year = root.path().join("1MIN/CHAIN/NSE/NIFTY/2026");
    fs::create_dir_all(&year).unwrap();
    fs::copy(
        ohlc().join("1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst"),
        year.join("2026-10-29.bin.zst"),
    )
    .unwrap();
    fs::write(year.join("2026-10-30.bin.zst"), b"").unwrap();
    touch(root.path(), "1MIN/INDEX/NSE/NIFTY", &["2026-10-28"]);
    let nifty = index_days(root.path(), "NIFTY").unwrap();
    assert_eq!(nifty.days.len(), 3);
    assert_eq!(
        chain_dates(&nifty.days),
        [date!(2026 - 10 - 29), date!(2026 - 10 - 30)]
    );
    let expiries = chain_expiries(
        root.path(),
        UnderlyingKind::Index,
        "NIFTY",
        &chain_dates(&nifty.days),
    );
    assert_eq!(
        expiries,
        BTreeMap::from([(date!(2026 - 10 - 29), date!(2026 - 11 - 03))])
    );
    let sensex = index_days(&ohlc(), "SENSEX").unwrap();
    assert_eq!(
        chain_expiries(
            &ohlc(),
            UnderlyingKind::Index,
            "SENSEX",
            &chain_dates(&sensex.days)
        ),
        BTreeMap::from([(date!(2024 - 03 - 28), date!(2024 - 04 - 05))])
    );
    let unclassified = [date!(2026 - 10 - 29)];
    assert!(chain_expiries(&ohlc(), UnderlyingKind::Index, "NIFTYNXT50", &unclassified).is_empty());
}

type Lists = (
    Vec<Calendar>,
    Vec<BTreeMap<Date, Timeframe>>,
    Vec<StockDerivativeDays>,
    Vec<String>,
);

fn day_lists(root: &Path) -> Lists {
    let mut calendars = vec![equity_days(root, Exchange::Nse)];
    let mut chains = Vec::new();
    for name in ["NIFTY", "SENSEX"] {
        for timeframe in Timeframe::every() {
            calendars.push(index_days_at(root, name, timeframe).unwrap());
            chains.push(chain_days_at(root, name, timeframe).unwrap());
        }
    }
    calendars.push(stock_days(root, "M&M").unwrap());
    let derivatives = vec![stock_derivative_days(root, "M&M").unwrap()];
    (calendars, chains, derivatives, chain_underlyings(root))
}

#[test]
fn coarser_cash_and_month_files_are_on_no_day_list_and_a_coarser_index_file_is_on_an_index_s() {
    let copy = tempfile::tempdir().unwrap();
    let root = copy.path();
    touch(root, "1MIN/INDEX/NSE/NIFTY", &["2024-03-27", "2024-03-28"]);
    touch(root, "1MIN/CHAIN/NSE/NIFTY", &["2024-03-28"]);
    touch(root, "1MIN/EQUITY/NSE", &["2024-03-28"]);
    touch(root, "1MIN/CHAIN/NSE/M_M", &["2024-03-28"]);
    let before = day_lists(root);
    for step in ["3MIN", "5MIN", "10MIN", "240MIN"] {
        touch(
            root,
            &format!("{step}/EQUITY/NSE"),
            &["2024-03-26", "2024-03-28"],
        );
    }
    for folder in ["EQUITY/NSE", "INDEX/BSE/DOL100"] {
        let folder = root.join("1MONTH").join(folder);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("2024.bin.zst"), b"").unwrap();
    }
    assert_eq!(day_lists(root), before);
    touch(root, "3MIN/INDEX/NSE/NIFTY", &["2024-03-26"]);
    assert_ne!(day_lists(root), before);
}
