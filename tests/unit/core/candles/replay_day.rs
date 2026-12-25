use super::futures::CandleFuture;
use super::*;
use crate::archive::chain::columns::QuantityField;
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg;
use crate::candles::path::PathOrder;
use crate::candles::path_day::path_columns;
use crate::candles::read::read_chain;
use crate::candles::scaled_days::{Scaled, write_day};
use crate::candles::share_scale::ScaleTables;
use crate::candles::support::{candle_fixtures, ohlc, path_week, place};
use crate::clock::replay::Replay;
use crate::clock::unix_second;
use crate::splits::{SplitKind, StockSplit};
use crate::view::View;
use time::macros::{date, time};

const LTP: Column = Column::Price(PriceField::Ltp);

fn nifty_on(date: Date) -> CandleReplayDay {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    CandleReplayDay::open_index(&ohlc(), nifty, date, &[LTP]).unwrap()
}

fn open_of(date: Date) -> u64 {
    unix_second(date, time!(09:15))
}

#[test]
fn each_frame_is_stamped_at_its_candles_close() {
    let day = nifty_on(date!(2026 - 10 - 29));
    let open = open_of(date!(2026 - 10 - 29));
    assert_eq!(day.second(0), open + 60);
    let minutes: Vec<u64> = day.seconds().iter().map(|s| (s - open) / 60).collect();
    assert_eq!(minutes, vec![1, 2, 3, 4, 5, 7, 8, 9, 10, 11]);
    assert_eq!(day.step_seconds(), 60);
    assert_eq!(
        (day.closed_by(open + 59), day.closed_by(open + 60)),
        (None, Some(0))
    );
    assert_eq!(day.closed_by(open + 6 * 60 + 59), Some(4));
}

#[test]
fn no_candle_is_seen_before_its_close() {
    let day = nifty_on(date!(2026 - 10 - 29));
    let open = open_of(date!(2026 - 10 - 29));
    let mut view = View::new(day.days());
    view.advance(open + 59);
    assert!(view.latest().is_none());
    view.advance(open + 60);
    assert_eq!(view.latest().and_then(|s| s.spot()), Some(2_420_040));
    view.advance(open + 119);
    assert_eq!(view.latest().and_then(|s| s.spot()), Some(2_420_040));
    view.advance(open + 120);
    assert_eq!(view.latest().and_then(|s| s.spot()), Some(2_420_540));
    let replay = Replay::new(View::new(day.days())).unwrap();
    assert_eq!(replay.first(), open + 60);
    assert_eq!(
        replay.view().latest().and_then(|s| s.spot()),
        Some(2_420_040)
    );
}

#[test]
fn a_chain_day_holds_the_headers_axis_and_expiry_and_each_candle_beside_its_close() {
    let day = nifty_on(date!(2026 - 10 - 29));
    let days = day.days();
    let chain = days.chain().unwrap();
    assert!(day.has_chain());
    assert_eq!(
        (chain.expiry_date(), day.expiry()),
        (date!(2026 - 11 - 03), Some(date!(2026 - 11 - 03)))
    );
    let axis = [2_410_000, 2_415_000, 2_420_000, 2_425_000, 2_430_000];
    assert_eq!((chain.strikes(0), day.strikes()), (&axis[..], &axis[..]));
    assert_eq!(
        chain.price(0, Side::Call, PriceField::Ltp, 2),
        Some(9_000 - 4_000 + 40)
    );
    assert_eq!(chain.price(2, Side::Call, PriceField::Ltp, 0), None);
    assert_eq!((chain.spot(7), chain.vix(7)), (Some(2_424_040), None));
    assert_eq!(
        (day.vix(7).close(), day.spot(0).high()),
        (None, Some(2_420_150))
    );
    let put = day.leg(3, Side::Put, 4).unwrap();
    assert_eq!(
        (put.close(), put.oi()),
        (Some(1_000 + 8_000 - 30 + 40), None)
    );
    assert_eq!(day.leg(0, Side::Call, 4).unwrap().iv(), None);
    assert_eq!(day.leg(0, Side::Call, 5), None);
    assert_eq!(
        (day.spot_symbol(), day.vix_symbol()),
        ("NSE:NIFTY50-INDEX", Some("NSE:INDIAVIX-INDEX"))
    );
    assert_eq!(
        day.files(),
        vec![
            PathBuf::from("1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst"),
            PathBuf::from("1MIN/FUTURES/NSE/NIFTY/2026/2026-10-29.bin.zst"),
        ]
    );
    assert!(day.refused().is_empty());
}

#[test]
fn a_day_with_a_spot_file_and_no_chain_holds_spot_and_vix_only() {
    let day = nifty_on(date!(2018 - 03 - 01));
    assert!(!day.has_chain());
    assert_eq!(
        (day.expiry(), day.strikes(), day.leg(0, Side::Call, 0)),
        (None, &[][..], None)
    );
    let days = day.days();
    let matrix = days.matrix(MatrixKind::IndexFno).unwrap();
    assert_eq!(
        matrix.symbols(),
        &["NIFTY".to_string(), "INDIAVIX".to_string()]
    );
    assert_eq!(
        matrix.price(0, 0, Leg::Spot, PriceField::Ltp),
        Some(1_050_000 + 40)
    );
    assert_eq!(
        matrix.price(0, 1, Leg::Spot, PriceField::Ltp),
        Some(1_610 + 40)
    );
    assert_eq!(
        (day.len(), day.vix(29).close()),
        (30, Some(1_610 + 58 + 40))
    );
    assert_eq!(day.files().len(), 2);
    let open = open_of(date!(2018 - 03 - 01));
    assert_eq!(day.second(0), open + 60);
    assert_eq!(
        Replay::new(View::new(day.days())).unwrap().first(),
        open + 60
    );
    let alone = nifty_on(date!(2018 - 03 - 02));
    assert_eq!(alone.days().matrices()[0].symbols(), &["NIFTY".to_string()]);
    assert_eq!((alone.vix(0).close(), alone.vix_symbol()), (None, None));
}

#[test]
fn a_stock_day_is_its_equity_row_alone() {
    let day =
        CandleReplayDay::open_stock(&ohlc(), "M&M", date!(2024 - 03 - 28), &[LTP], None).unwrap();
    assert_eq!((day.len(), day.spot_symbol()), (29, "NSE:M&M-EQ"));
    let days = day.days();
    let matrix = days.matrix(MatrixKind::Stocks).unwrap();
    assert_eq!(matrix.symbols(), &["M&M".to_string()]);
    assert_eq!(
        matrix.price(0, 0, Leg::Spot, PriceField::Ltp),
        Some(195_000 + 40)
    );
    let open = open_of(date!(2024 - 03 - 28));
    assert_eq!(day.second(15), open + 17 * 60);
    assert_eq!(day.spot(15).open(), Some(195_000 + 5 * 16));
    let absent =
        CandleReplayDay::open_stock(&ohlc(), "ABSENT", date!(2024 - 03 - 28), &[LTP], None);
    let not_listed = CandleDayError::NotListed {
        symbol: "NSE:ABSENT-EQ".to_string(),
    };
    assert_eq!(absent.unwrap_err(), not_listed);
}

fn sids_on(name: &str) -> Result<CandleReplayDay, CandleDayError> {
    let root = candle_fixtures().join("SIDS");
    CandleReplayDay::open_stock(&root, name, date!(2026 - 10 - 29), &[LTP], None)
}

#[test]
fn a_stock_day_reads_bse_futures_when_nse_holds_none_of_its_futures() {
    let day = sids_on("INFY").unwrap();
    assert_eq!(day.spot_symbol(), "NSE:INFY-EQ");
    let futures = day.futures().unwrap();
    let file = "1MIN/FUTURES/BSE/INFY/2026/2026-10-29.bin.zst";
    assert_eq!(futures.file(), PathBuf::from(file));
    assert_eq!(futures.expiries(), vec![date!(2026 - 11 - 26)]);
    assert_eq!(
        futures.symbol(date!(2026 - 11 - 26)),
        Some("BSE:INFY26NOVFUT")
    );
    let mm = sids_on("M&M").unwrap();
    let nse = "1MIN/FUTURES/NSE/M_M/2026/2026-10-29.bin.zst";
    assert_eq!(mm.futures().unwrap().file(), PathBuf::from(nse));
}

#[test]
fn a_stock_day_with_futures_and_no_equity_row_is_its_futures_with_the_spot_unknown() {
    let day = sids_on("NIFTYNXT50").unwrap();
    let futures = day.futures().unwrap();
    let file = "1MIN/FUTURES/NSE/NIFTYNXT50/2026/2026-10-29.bin.zst";
    assert_eq!(day.files(), vec![PathBuf::from(file)]);
    assert_eq!(day.len(), 3);
    assert_eq!(day.spot_symbol(), "NSE:NIFTYNXT50-EQ");
    let seconds: Vec<u64> = (0..3).map(|frame| futures.second(frame)).collect();
    assert_eq!(day.seconds(), seconds);
    assert_eq!(day.spot(0).close(), None);
    let days = day.days();
    let matrix = days.matrix(MatrixKind::Stocks).unwrap();
    assert_eq!(matrix.symbols(), &["NIFTYNXT50".to_string()]);
    assert_eq!(matrix.price(0, 0, Leg::Spot, PriceField::Ltp), None);
    assert!(futures.close(0, date!(2026 - 11 - 24)).is_some());
    let copy = tempfile::tempdir().unwrap();
    let held = copy.path().join(file);
    std::fs::create_dir_all(held.parent().unwrap()).unwrap();
    std::fs::copy(candle_fixtures().join("SIDS").join(file), &held).unwrap();
    let on = date!(2026 - 10 - 29);
    let alone = CandleReplayDay::open_stock(copy.path(), "NIFTYNXT50", on, &[LTP], None).unwrap();
    assert_eq!((alone.len(), alone.files().len()), (3, 1));
    let none = CandleReplayDay::open_stock(copy.path(), "INFY", on, &[LTP], None).unwrap_err();
    let missing = CandleDayError::Missing {
        name: "INFY".to_string(),
        date: on,
    };
    assert_eq!(none, missing);
}

#[test]
fn a_101_strike_375_minute_day_holds_under_a_mebibyte_of_columns() {
    let sensex = Underlying::from_name("SENSEX").unwrap();
    let day = CandleReplayDay::open_index(&ohlc(), sensex, date!(2024 - 03 - 28), &[LTP]).unwrap();
    let columns = day.days().heap_bytes();
    assert_eq!(columns, 375 * 32 + 8 + 101 * 8 + 2 * 375 * 101 * 4);
    assert!(columns < 1 << 20);
    let candles = (2 * 375 + 2 * 375 * 101) * size_of::<Cell>();
    let futures = day.futures().unwrap();
    let symbol = "BSE:SENSEX24APRFUT".len();
    let held =
        375 * size_of::<u64>() + size_of::<CandleFuture>() + 375 * size_of::<Cell>() + symbol;
    assert_eq!(futures.heap_bytes(), held);
    assert_eq!(day.heap_bytes(), columns + candles + held);
}

#[test]
fn a_candle_day_holds_its_futures_file_each_close_beside_its_minute() {
    let day = nifty_on(date!(2026 - 10 - 29));
    let futures = day.futures().unwrap();
    assert_eq!(
        futures.expiries(),
        vec![date!(2026 - 11 - 24), date!(2026 - 12 - 29)]
    );
    let open = open_of(date!(2026 - 10 - 29));
    let (near, mid) = (date!(2026 - 11 - 24), date!(2026 - 12 - 29));
    assert_eq!(futures.closed_by(open + 59), None);
    let first = futures.closed_by(open + 60).unwrap();
    assert_eq!(futures.second(first), open + 60);
    assert_eq!(futures.close(first, near), Some(2_431_000 + 40));
    let third = futures.closed_by(open + 4 * 60 + 59).unwrap();
    assert_eq!(futures.second(third), open + 4 * 60);
    assert_eq!(futures.close(third, near), Some(2_431_000 + 3 * 400 + 40));
    assert_eq!(futures.close(third, mid), None);
    assert_eq!(futures.close(first, date!(2026 - 10 - 27)), None);
    assert!(futures.holds(mid) && !futures.holds(date!(2026 - 10 - 27)));
}

#[test]
fn a_candle_future_keeps_each_minute_whole_with_its_symbol_and_is_found_by_its_close() {
    let day = nifty_on(date!(2026 - 10 - 29));
    let futures = day.futures().unwrap();
    let open = open_of(date!(2026 - 10 - 29));
    let (near, mid) = (date!(2026 - 11 - 24), date!(2026 - 12 - 29));
    assert_eq!(futures.symbol(near), Some("NSE:NIFTY26NOVFUT"));
    assert_eq!(futures.symbol(mid), Some("NSE:NIFTY26DECFUT"));
    assert_eq!(futures.symbol(date!(2026 - 10 - 27)), None);
    assert_eq!(futures.at(open + 60), Some(0));
    assert_eq!(futures.at(open + 61), None);
    assert_eq!(futures.at(open + 6 * 60), None);
    let first = futures.cell(0, near).unwrap();
    let whole = (
        first.open(),
        first.high(),
        first.low(),
        first.close(),
        first.volume(),
        first.oi(),
    );
    let opening = 2_431_000;
    let expected = (
        Some(opening),
        Some(opening + 150),
        Some(opening - 100),
        Some(opening + 40),
        Some(1_500),
        Some(9_000_000),
    );
    assert_eq!(whole, expected);
    let fourth = futures.at(open + 4 * 60).unwrap();
    let gap = futures.cell(fourth, mid).unwrap();
    assert_eq!((gap.close(), gap.volume()), (None, None));
    assert_eq!(futures.cell(fourth, near).unwrap().volume(), Some(1_500));
    assert_eq!(futures.cell(0, date!(2026 - 10 - 27)), None);
}

#[test]
fn a_day_with_no_futures_file_names_the_file_it_looked_for() {
    let spot = nifty_on(date!(2018 - 03 - 01));
    let missing = NoCandleFutures::NoFile {
        file: "1MIN/FUTURES/NSE/NIFTY/2018/2018-03-01.bin.zst".to_string(),
    };
    assert_eq!(spot.futures().unwrap_err(), &missing);
    let stock =
        CandleReplayDay::open_stock(&ohlc(), "M&M", date!(2024 - 03 - 28), &[LTP], None).unwrap();
    let missing = NoCandleFutures::NoFile {
        file: "1MIN/FUTURES/NSE/M_M/2024/2024-03-28.bin.zst".to_string(),
    };
    assert_eq!(stock.futures().unwrap_err(), &missing);
    assert_eq!(stock.files().len(), 1);
}

#[test]
fn what_candles_do_not_carry_is_refused_by_name() {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let on = date!(2026 - 10 - 29);
    let open = |columns: &[Column]| CandleReplayDay::open_index(&ohlc(), nifty, on, columns);
    let oi = Column::Quantity(QuantityField::Oi);
    assert_eq!(open(&[oi]).unwrap_err(), CandleDayError::Column("oi"));
    let bid = Column::Price(PriceField::Bid);
    assert_eq!(open(&[bid]).unwrap_err(), CandleDayError::Column("bid"));
    let banknifty = Underlying::from_name("BANKNIFTY").unwrap();
    let missing = CandleReplayDay::open_index(&ohlc(), banknifty, on, &[LTP]);
    assert!(matches!(missing, Err(CandleDayError::Missing { .. })));
    let nifty100 = Underlying::from_name("NIFTY100").unwrap();
    let unclassified = CandleReplayDay::open_index(&ohlc(), nifty100, on, &[LTP]);
    assert!(matches!(
        unclassified,
        Err(CandleDayError::Unclassified { .. })
    ));
}

#[test]
fn a_chain_days_four_points_a_minute_are_the_ones_its_ohlc_run_walks() {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    for date in [date!(2026 - 08 - 31), date!(2026 - 09 - 02)] {
        let day = CandleReplayDay::open_index(&path_week(), nifty, date, &[LTP]).unwrap();
        let relative = format!("1MIN/CHAIN/NSE/NIFTY/2026/{date}.bin.zst");
        let chain = read_chain(&path_week(), &place(&relative)).unwrap();
        let walked = path_columns(&chain, nifty, PathOrder::LowFirst);
        assert_eq!(walked.len(), 4 * day.len(), "{date}");
        assert_eq!(
            day.path_columns(PathOrder::LowFirst),
            Some(walked),
            "{date}"
        );
    }
    let spot_only = nifty_on(date!(2018 - 03 - 01));
    assert_eq!(spot_only.path_columns(PathOrder::LowFirst), None);
}

#[test]
fn a_stock_s_day_before_a_split_shows_its_share_at_the_price_it_traded_at() {
    let root = tempfile::tempdir().unwrap();
    let on = date!(2024 - 09 - 20);
    let day = Scaled {
        date: on,
        cash: 148_850,
        future: Some((date!(2024 - 09 - 26), 298_000)),
        chain: None,
    };
    write_day(root.path(), "RELIANCE", &day);
    let split = |new_shares| StockSplit {
        id: 1,
        symbol: "RELIANCE".into(),
        first_day: date!(2024 - 10 - 28),
        new_shares,
        old_shares: 1,
        kind: Some(SplitKind::Split),
        confirmed: true,
        event: None,
    };
    let shown = |rows: &[StockSplit]| {
        let share = ShareScale::of(root.path(), "RELIANCE", rows, ScaleTables::default());
        CandleReplayDay::open_stock(root.path(), "RELIANCE", on, &[LTP], share.as_ref()).unwrap()
    };
    let put_back = shown(&[split(2)]);
    assert_eq!(put_back.spot(0).close(), Some(297_700));
    let walked = put_back.days().matrices()[0].price(0, 0, Leg::Spot, PriceField::Ltp);
    assert_eq!(walked, Some(297_700));
    let futures = put_back.futures().unwrap();
    assert_eq!(futures.close(0, date!(2024 - 09 - 26)), Some(298_000));
    let scale = put_back.share_scale().unwrap().unwrap();
    assert_eq!(scale.traded.ratio(), (2, 1));
    let unexplained = shown(&[split(3)]);
    assert_eq!(unexplained.spot(0).close(), Some(148_850));
    let why = unexplained.share_scale().unwrap_err();
    assert!(why.ends_with("2.002 times its share, which no confirmed split explains"));
    assert_eq!(shown(&[]).share_scale(), Ok(None));
}
