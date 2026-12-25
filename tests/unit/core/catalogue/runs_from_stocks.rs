use super::*;
use crate::archive::source::opens::take;
use crate::candles::calendar::stock_days;
use crate::catalogue::candles::stock_candle_catalogue;
use crate::costs::support::seed_rows::stock_seed_rows;
use crate::tables::Segment;
use tempfile::TempDir;
use time::Duration;

const STOCK: &str = "M&M";
const HELD: [&str; 3] = ["2026-10-29", "2026-11-24", "2027-02-23"];
const FAR_EXPIRY: Date = date!(2026 - 12 - 29);
const AUGUST: Date = date!(2026 - 08 - 25);
const SEPTEMBER: Date = date!(2026 - 09 - 29);
const FIRST: Date = date!(2026 - 08 - 20);
const AFTER_AUGUST: Date = date!(2026 - 08 - 26);

fn stock_rows() -> Rows {
    let lot = |kind| LotSizeRow {
        underlying: STOCK.to_string(),
        instrument_kind: kind,
        first_expiry: SEPTEMBER,
        ..lot_sizes()[0].clone()
    };
    let charged = stock_seed_rows();
    let shares = [
        InstrumentKind::EquityIntraday,
        InstrumentKind::EquityDelivery,
    ];
    let cash = shares.into_iter().flat_map(|kind| {
        let futures = charged
            .iter()
            .filter(|row| row.instrument_kind == InstrumentKind::StockFuture);
        futures.map(move |row| ChargeRow {
            instrument_kind: kind,
            ..row.clone()
        })
    });
    let open = sessions().into_iter().map(|row| SessionRow {
        segment: Segment::Cm,
        ..row
    });
    Rows {
        lots: vec![
            lot(InstrumentKind::StockOption),
            lot(InstrumentKind::StockFuture),
        ],
        charges: charged.iter().cloned().chain(cash).collect(),
        sessions: sessions().into_iter().chain(open).collect(),
    }
}

fn expiry_on(date: Date) -> Date {
    if date <= AUGUST { AUGUST } else { SEPTEMBER }
}

fn write_dated(root: &Path, group: &str, date: Date) {
    let folder = Path::new("1MIN").join(group);
    let from = candle_fixtures().join("SIDS").join(&folder).join("2026");
    let packed = fs::read(from.join(format!("{}.bin.zst", HELD[0]))).unwrap();
    let mut raw = zstd::decode_all(&packed[..]).unwrap();
    let dates = [date, expiry_on(date), FAR_EXPIRY].map(|date| date.to_string());
    for at in 0..raw.len().saturating_sub(HELD[0].len()) {
        let there = &mut raw[at..at + HELD[0].len()];
        if let Some(which) = HELD.iter().position(|held| *there == *held.as_bytes()) {
            there.copy_from_slice(dates[which].as_bytes());
        }
    }
    let to = root.join(folder).join(date.year().to_string());
    fs::create_dir_all(&to).unwrap();
    let packed = zstd::encode_all(&raw[..], 1).unwrap();
    fs::write(to.join(format!("{date}.bin.zst")), packed).unwrap();
}

fn stock_root(days: impl Iterator<Item = Date>) -> TempDir {
    let held = tempfile::tempdir().unwrap();
    for date in days {
        for group in ["CHAIN/NSE/M_M", "FUTURES/NSE/M_M", "EQUITY/NSE"] {
            write_dated(held.path(), group, date);
        }
    }
    held
}

fn a_week() -> TempDir {
    stock_root((0..12).map(|after| FIRST + Duration::days(after)))
}

fn stock_first(rows: &Rows, root: &Path) -> RunsFrom {
    let days = stock_days(root, STOCK).unwrap().days;
    let chain = chain_dates(&days).into_iter();
    let known = chain.map(|date| (date, expiry_on(date))).collect();
    let inputs = rows.inputs(root, Timeframe::MINUTE);
    stock_runs_from(&inputs, STOCK, &days, &known)
}

fn stock_accepted(rows: &Rows, root: &Path) -> RunsFrom {
    let inputs = rows.inputs(root, Timeframe::MINUTE);
    let days = stock_days(root, STOCK).unwrap().days;
    let each = [OPTIONS, FUTURES, EQUITY].map(|instrument| {
        let dates = days.iter().map(|day| day.date);
        let first = first_accepted(dates, instrument, |query| {
            stock_candle_catalogue(&inputs, STOCK, query, 0)
        });
        (instrument, first)
    });
    BTreeMap::from(each)
}

#[test]
fn a_stock_s_options_futures_and_shares_each_run_from_their_own_first_day() {
    let held = a_week();
    let monday = date!(2026 - 08 - 24);
    let friday = date!(2026 - 08 - 28);
    let of = |options, futures, equity| {
        BTreeMap::from([(OPTIONS, options), (FUTURES, futures), (EQUITY, equity)])
    };
    let only = |kind, from| stock_rows().charges_from(&[kind], from);
    let cases = [
        (
            stock_rows(),
            of(Some(AFTER_AUGUST), Some(AFTER_AUGUST), Some(FIRST)),
        ),
        (
            stock_rows().lots_from(AUGUST),
            of(Some(FIRST), Some(FIRST), Some(FIRST)),
        ),
        (
            only(InstrumentKind::StockOption, friday),
            of(Some(friday), Some(AFTER_AUGUST), Some(FIRST)),
        ),
        (
            only(InstrumentKind::StockFuture, friday),
            of(Some(AFTER_AUGUST), Some(friday), Some(FIRST)),
        ),
        (
            only(InstrumentKind::EquityIntraday, monday),
            of(Some(AFTER_AUGUST), Some(AFTER_AUGUST), Some(monday)),
        ),
        (
            Rows {
                lots: Vec::new(),
                ..stock_rows()
            },
            of(None, None, Some(FIRST)),
        ),
    ];
    for (at, (rows, expected)) in cases.iter().enumerate() {
        let accepted = stock_accepted(rows, held.path());
        assert_eq!(accepted, *expected, "case {at}: the catalogue itself");
        assert_eq!(stock_first(rows, held.path()), *expected, "case {at}");
    }
}

#[test]
fn a_stock_s_futures_are_found_by_opening_a_few_headers_and_an_unread_one_is_passed_over() {
    let held = stock_root((0..32).map(|after| date!(2026 - 08 - 04) + Duration::days(after)));
    let rows = stock_rows();
    take(held.path());
    let expected = Some(AFTER_AUGUST);
    assert_eq!(stock_first(&rows, held.path())[FUTURES], expected);
    let opened: Vec<_> = take(held.path())
        .into_iter()
        .filter(|(path, _)| path.to_string_lossy().contains("FUTURES"))
        .collect();
    assert!((1..=6).contains(&opened.len()), "{opened:?}");
    for (path, _) in &opened {
        let whole = fs::read(held.path().join(path)).unwrap();
        fs::write(held.path().join(path), b"not a candle file").unwrap();
        let expected = stock_accepted(&rows, held.path())[FUTURES];
        let first = stock_first(&rows, held.path())[FUTURES];
        assert_eq!(first, expected, "{path:?} unread");
        fs::write(held.path().join(path), whole).unwrap();
    }
}

#[test]
fn a_stock_without_a_day_of_an_instrument_has_no_first_day_of_it() {
    let held = tempfile::tempdir().unwrap();
    write_dated(held.path(), "EQUITY/NSE", FIRST);
    let first = stock_first(&stock_rows(), held.path());
    let expected = [(EQUITY, Some(FIRST)), (FUTURES, None), (OPTIONS, None)];
    assert_eq!(first, BTreeMap::from(expected));
}
