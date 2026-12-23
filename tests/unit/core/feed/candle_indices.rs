use super::*;
use crate::candles::support::{candle_fixtures, ohlc};
use time::macros::date;

fn listed(root: std::path::PathBuf) -> Vec<IndexRow> {
    CandleFiles { root }.indices()
}

fn named<'a>(rows: &'a [IndexRow], name: &str) -> &'a IndexRow {
    rows.iter().find(|row| row.name == name).expect(name)
}

#[test]
fn every_index_folder_is_listed_by_exchange_and_name_with_its_dates() {
    let rows = listed(ohlc());
    let order: Vec<(&str, &str)> = rows
        .iter()
        .map(|row| (row.exchange.name(), row.name.as_str()))
        .collect();
    let mut sorted = order.clone();
    sorted.sort_unstable();
    assert_eq!(order, sorted);
    let unclassified = named(&rows, "NIFTY100");
    assert_eq!(unclassified.exchange, Exchange::Nse);
    assert_eq!(
        unclassified.key.map(|key| key.to_string()).as_deref(),
        Some("IDX:NSE:NIFTY100")
    );
    assert_eq!(
        (unclassified.first_date, unclassified.last_date),
        (date!(2024 - 03 - 28), date!(2024 - 03 - 28))
    );
    let nifty = named(&rows, "NIFTY");
    assert_eq!(
        (nifty.first_date, nifty.last_date),
        (date!(2018 - 03 - 01), date!(2026 - 10 - 29))
    );
    assert_eq!(named(&rows, "SENSEX").exchange, Exchange::Bse);
}

#[test]
fn a_name_comes_from_the_newest_header_and_one_too_long_for_a_key_has_none() {
    let rows = listed(candle_fixtures().join("INDICES"));
    let spaced = named(&rows, "NIFTY 200");
    assert_eq!(
        spaced.key.map(|key| key.to_string()).as_deref(),
        Some("IDX:NSE:NIFTY 200")
    );
    assert_eq!(
        (spaced.first_date, spaced.last_date),
        (date!(2024 - 03 - 27), date!(2024 - 03 - 28))
    );
    assert!(rows.iter().all(|row| row.name != "NIFTY_200"));
    let long = named(&rows, "NIFTY MIDSMALLCAP 400");
    assert_eq!(long.key, None);
    assert_eq!(rows.len(), 2);
}

#[test]
fn an_index_s_days_are_its_folder_s_well_named_files() {
    let files = CandleFiles { root: ohlc() };
    let days = files.index_dates(Exchange::Nse, "NIFTY");
    assert_eq!(
        days,
        vec![
            date!(2018 - 03 - 01),
            date!(2018 - 03 - 02),
            date!(2026 - 10 - 29)
        ]
    );
    assert!(files.index_dates(Exchange::Nse, "NOSUCH").is_empty());
}
