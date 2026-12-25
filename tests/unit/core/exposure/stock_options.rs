use super::support::{ms, parts_sum, rates, row_on, view_day};
use crate::backtest::support::sessions;
use crate::candles::iv::IvForm;
use crate::candles::support::candle_fixtures;
use crate::exchange::{Exchange, UnderlyingKind};
use crate::exposure::attribution::{Attributed, Attribution, Given, STEP_SECONDS};
use crate::exposure::day::Market;
use crate::exposure::minutes::{MinuteBasis, Mixed};
use crate::exposure::step::ViewPart;
use crate::exposure::stored::StoredView;
use crate::exposure::walk::walk;
use crate::results::daily::DataSource;
use crate::results::fills::Side;
use crate::results::support::trade;
use crate::results::trades::{OptionType, Trade};
use std::sync::atomic::AtomicBool;
use time::Date;
use time::macros::{date, time};

const DAY: Date = date!(2026 - 10 - 29);
const EXPIRY: Date = date!(2026 - 11 - 24);
const LOT: i64 = 400;
const FIRST_CLOSE: i64 = 2_040;
const LAST_CLOSE: i64 = 2_020;
const ENTRY: i64 = 2_030;
const EXIT: i64 = 2_050;

fn sold_put(symbol: &str, strike: i64) -> StoredView {
    let sold = Trade {
        underlying: symbol.to_string(),
        option_type: Some(OptionType::Pe),
        strike: Some(strike),
        expiry: Some(EXPIRY),
        entry_ts: ms(DAY, time!(09:16)),
        exit_ts: Some(ms(DAY, time!(09:18))),
        entry_date: DAY,
        side: Side::Sell,
        quantity: LOT,
        entry_price: ENTRY,
        exit_price: Some(EXIT),
        ..trade(1)
    };
    let mut day = view_day(DAY, Some(-LOT * (EXIT - ENTRY)));
    day.day.data_source = Some(DataSource::Candles);
    StoredView {
        underlying: symbol.to_string(),
        kind: UnderlyingKind::Stock,
        trades: vec![sold],
        days: vec![day],
        exchange: Exchange::Nse,
        iv: Some(IvForm::Black76),
        share_scales: Vec::new(),
    }
}

fn attributed(stored: &StoredView) -> Attributed {
    let empty = tempfile::tempdir().unwrap();
    let (rates, sessions) = (rates(), sessions());
    let mut part = Attribution::new(Given {
        view: "base",
        kind: stored.kind,
        trades: &stored.trades,
        days: &stored.days,
        market: Market {
            exchange: stored.exchange,
            rates: &rates,
            sessions: &sessions,
            step_seconds: STEP_SECONDS,
        },
        minutes: MinuteBasis {
            folder: true,
            iv: stored.iv,
        },
    });
    let opened = part.dates();
    let source = Mixed {
        seconds: stored.sources(empty.path()),
        minutes: Some(stored.minute_days(&candle_fixtures().join("SIDS"), stored.iv)),
    };
    let stop = AtomicBool::new(false);
    walk(source, opened, &mut part, &mut |_, _| {}, &stop).unwrap();
    part.finish()
}

#[test]
fn a_stock_option_s_day_is_attributed_from_its_own_chain_s_minutes() {
    for (symbol, strike) in [("INFY", 150_000), ("M&M", 320_000)] {
        let stored = sold_put(symbol, strike);
        let attributed = attributed(&stored);
        let row = row_on(&attributed, DAY);
        assert_eq!(row.unknown, None, "{symbol} {row:?}");
        assert!(row.reads >= 2, "{symbol} {row:?}");
        let paid = -LOT * (FIRST_CLOSE - ENTRY) - LOT * (EXIT - LAST_CLOSE);
        assert_eq!(row.execution, Some(paid), "{symbol}");
        assert_eq!(row.unread, Some(0), "{symbol}");
        let gross = -LOT * (EXIT - ENTRY);
        assert_eq!(parts_sum(row) + row.residual.unwrap(), gross, "{symbol}");
        assert_ne!(row.vega, Some(0), "{symbol}");
        let book = attributed.book.first().unwrap();
        assert!(book.delta.unwrap() > 0.0, "{symbol} {book:?}");
    }
}
