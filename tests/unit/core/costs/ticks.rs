use super::*;
use crate::candles::stock_price::StockPrices;
use crate::sim::quote::Instrument;
use std::io::Write;
use time::macros::date;

const HEADER: &str = "EXCH_ID,SEGMENT,SECURITY_ID,ISIN,INSTRUMENT,UNDERLYING_SECURITY_ID,UNDERLYING_SYMBOL,SYMBOL_NAME,DISPLAY_NAME,INSTRUMENT_TYPE,SERIES,LOT_SIZE,SM_EXPIRY_DATE,STRIKE_PRICE,OPTION_TYPE,TICK_SIZE";
const EXPIRY: Date = date!(2026 - 12 - 29);
const LISTED: Date = date!(2026 - 12 - 11);

fn row(
    exchange: &str,
    instrument: &str,
    underlying: &str,
    strike: &str,
    side: &str,
    tick: &str,
) -> String {
    format!(
        "{exchange},D,1,NA,{instrument},2,{underlying},X,X,OP,NA,500.0,2026-12-29,{strike},{side},{tick}"
    )
}

fn kept(rows: &[String]) -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    let mut text = format!("{HEADER}\n");
    for line in rows {
        text.push_str(line);
        text.push('\n');
    }
    let file = std::fs::File::create(folder.path().join(kept_name(LISTED))).unwrap();
    let mut encoder = zstd::Encoder::new(file, 1).unwrap().auto_finish();
    encoder.write_all(text.as_bytes()).unwrap();
    folder
}

fn stock_option(strike_paise: i64, option_type: OptionType) -> Instrument {
    Instrument::stock_option(9, option_type, strike_paise, EXPIRY)
}

#[test]
fn a_dhan_file_gives_each_listed_option_its_own_tick_on_its_day() {
    let folder = kept(&[
        row("NSE", "OPTSTK", "IDEA", "8.00000", "CE", "1.0000"),
        row("NSE", "OPTSTK", "IDEA", "8.00000", "PE", "1.0000"),
        row("NSE", "OPTSTK", "RELIANCE", "1400.00000", "CE", "5.0000"),
        row("BSE", "OPTSTK", "IDEA", "9.50000", "CE", "1.0000"),
        row("NSE", "FUTSTK", "IDEA", "0.00000", "XX", "1.0000"),
    ]);
    let dates = [LISTED, date!(2026 - 12 - 10)];
    let ticks = SaleTicks::read(folder.path(), &dates, Exchange::Nse, "IDEA").unwrap();
    let floor = |date, strike, side| {
        ticks.floor(
            date,
            &stock_option(strike, side),
            Exchange::Nse,
            Some(30_000),
        )
    };
    let dhan = |tick_paise| {
        Some(SaleFloor {
            tick_paise,
            source: TickSource::Dhan,
        })
    };
    assert_eq!(floor(LISTED, 800, OptionType::Ce), dhan(1));
    assert_eq!(floor(LISTED, 800, OptionType::Pe), dhan(1));
    let ruled = Some(SaleFloor {
        tick_paise: 5,
        source: TickSource::NseRule,
    });
    assert_eq!(floor(LISTED, 950, OptionType::Ce), ruled);
    assert_eq!(floor(date!(2026 - 12 - 10), 800, OptionType::Ce), ruled);
}

#[test]
fn before_dhan_files_nse_rule_takes_the_underlyings_last_known_price() {
    let ticks = SaleTicks::default();
    let floor = |instrument: &Instrument, exchange, underlying| {
        ticks.floor(LISTED, instrument, exchange, underlying)
    };
    let ruled = |tick_paise| {
        Some(SaleFloor {
            tick_paise,
            source: TickSource::NseRule,
        })
    };
    let stock = stock_option(80_000, OptionType::Ce);
    assert_eq!(floor(&stock, Exchange::Nse, Some(24_999)), ruled(1));
    assert_eq!(floor(&stock, Exchange::Nse, Some(25_000)), ruled(5));
    let unknown = Some(SaleFloor {
        tick_paise: 1,
        source: TickSource::Unknown,
    });
    assert_eq!(floor(&stock, Exchange::Nse, None), unknown);
    assert_eq!(floor(&stock, Exchange::Bse, Some(24_999)), ruled(5));
    let index = Instrument::option(72, OptionType::Pe, 2_500_000, EXPIRY);
    assert_eq!(floor(&index, Exchange::Nse, None), ruled(5));
    assert_eq!(floor(&index, Exchange::Bse, None), ruled(5));
    assert_eq!(
        TickSource::NseRule.note(),
        Some("NSE's rule, its start date not known")
    );
    assert_eq!(TickSource::Dhan.note(), None);
    assert_eq!(
        TickSource::Unknown.note(),
        Some("tick unknown: floored at 1 paisa")
    );
    assert_eq!(TickSource::Unknown.name(), "unknown");
}

#[test]
fn the_sale_s_price_is_the_spot_else_the_stock_s_last_earlier_price() {
    let root = crate::candles::support::candle_fixtures().join("SIDS");
    let ticks = SaleTicks::default().with_prices(StockPrices::of(&root, "M&M"));
    let day = date!(2026 - 10 - 29);
    let first_close = 1_793_245_560;
    assert_eq!(ticks.price_of(day, first_close, Some(800)), Some(800));
    assert_eq!(ticks.price_of(day, first_close, None), Some(320_040));
    assert_eq!(ticks.price_of(day, first_close - 1, None), None);
    assert_eq!(SaleTicks::default().price_of(day, first_close, None), None);
}

#[test]
fn a_dhan_file_with_no_tick_column_is_refused_and_a_missing_day_is_no_file() {
    let folder = tempfile::tempdir().unwrap();
    let file = std::fs::File::create(folder.path().join(kept_name(LISTED))).unwrap();
    let mut encoder = zstd::Encoder::new(file, 1).unwrap().auto_finish();
    encoder.write_all(b"EXCH_ID,SEGMENT\nNSE,D\n").unwrap();
    drop(encoder);
    let refused = SaleTicks::read(folder.path(), &[LISTED], Exchange::Nse, "IDEA").unwrap_err();
    assert!(refused.to_string().contains("INSTRUMENT"), "{refused}");
    let none = SaleTicks::read(
        folder.path(),
        &[date!(2026 - 12 - 12)],
        Exchange::Nse,
        "IDEA",
    )
    .unwrap();
    assert_eq!(none, SaleTicks::default());
}

#[test]
fn a_tick_or_strike_that_is_not_whole_paise_leaves_the_contract_to_the_rule() {
    let folder = kept(&[
        row("NSE", "OPTSTK", "IDEA", "8.00000", "CE", "0.5000"),
        row("NSE", "OPTSTK", "IDEA", "8.12500", "PE", "1.0000"),
    ]);
    let ticks = SaleTicks::read(folder.path(), &[LISTED], Exchange::Nse, "IDEA").unwrap();
    let ruled = Some(SaleFloor {
        tick_paise: 1,
        source: TickSource::NseRule,
    });
    let floor = |strike, side| {
        ticks.floor(
            LISTED,
            &stock_option(strike, side),
            Exchange::Nse,
            Some(800),
        )
    };
    assert_eq!(floor(800, OptionType::Ce), ruled);
    assert_eq!(floor(812, OptionType::Pe), ruled);
}
