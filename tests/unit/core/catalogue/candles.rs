use super::*;
use crate::backtest::support::{lot_sizes, sessions};
use crate::candles::names::Timeframe;
use crate::candles::support::candle_fixtures;
use crate::costs::support::seeded_charges;
use crate::tables::LotSizeRow;
use time::macros::date;

fn run_week() -> std::path::PathBuf {
    candle_fixtures().join("RUN")
}

fn entry(lots: &[LotSizeRow], name: &str, from: Date, to: Date) -> UnderlyingEntry {
    let root = run_week();
    let (sessions, charges) = (sessions(), seeded_charges().to_vec());
    let inputs = CandleInputs {
        root: &root,
        timeframe: Timeframe::MINUTE,
        lot_sizes: lots,
        charges: &charges,
        sessions: &sessions,
    };
    let query = Query {
        from: Some(from),
        to: Some(to),
        include_untrusted_days: false,
    };
    let catalogue = candle_catalogue(&inputs, Underlying::from_name(name).unwrap(), &query, 7);
    assert_eq!(catalogue.as_of_ts, 7);
    let range = catalogue.range.as_ref().unwrap();
    assert_eq!(
        (range.from.as_deref(), range.to.as_deref()),
        (
            Some(from.to_string().as_str()),
            Some(to.to_string().as_str())
        )
    );
    catalogue.underlyings.into_iter().next().unwrap()
}

fn codes(entry: &UnderlyingEntry) -> Vec<(&'static str, Option<&str>)> {
    entry.instruments[0]
        .reasons
        .as_ref()
        .unwrap()
        .iter()
        .map(|reason| (reason.code, reason.fields.get("expiry").map(String::as_str)))
        .collect()
}

#[test]
fn a_chain_week_with_its_rows_is_backtestable_on_its_chain_days() {
    let found = entry(
        &lot_sizes(),
        "NIFTY",
        date!(2026 - 07 - 27),
        date!(2026 - 07 - 31),
    );
    let options = &found.instruments[0];
    assert!(found.backtestable && options.backtestable == Some(true));
    assert_eq!(
        (options.instrument, options.source.as_str(), options.days),
        ("options", "1MIN/CHAIN/NIFTY", 5)
    );
    assert_eq!(
        (options.first_date.as_deref(), options.last_date.as_deref()),
        (Some("2026-07-27"), Some("2026-07-31"))
    );
    assert_eq!(
        (found.exchange, found.derivatives_segment),
        (Some("NSE"), Some("NFO"))
    );
}

#[test]
fn each_chain_expiry_needs_its_lot_row() {
    let later = [LotSizeRow {
        first_expiry: date!(2026 - 08 - 04),
        ..lot_sizes()[1].clone()
    }];
    let found = entry(
        &later,
        "NIFTY",
        date!(2026 - 07 - 27),
        date!(2026 - 07 - 31),
    );
    assert!(!found.backtestable);
    assert_eq!(codes(&found), [("no_lot_size", Some("2026-07-28"))]);
    let after = entry(
        &later,
        "NIFTY",
        date!(2026 - 07 - 29),
        date!(2026 - 07 - 31),
    );
    assert!(after.backtestable);
}

#[test]
fn a_range_without_a_chain_day_has_no_days() {
    let found = entry(
        &lot_sizes(),
        "NIFTY",
        date!(2026 - 08 - 01),
        date!(2026 - 08 - 02),
    );
    assert_eq!(codes(&found), [("no_days", None)]);
    assert_eq!(found.instruments[0].days, 0);
}

#[test]
fn an_index_with_no_exchange_is_unclassified() {
    let found = entry(
        &lot_sizes(),
        "NIFTY100",
        date!(2026 - 07 - 27),
        date!(2026 - 07 - 31),
    );
    assert_eq!(codes(&found), [("unclassified", None)]);
    assert_eq!(found.reasons[0].code, "unclassified");
}
