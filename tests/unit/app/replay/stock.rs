use super::*;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);

fn archive() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples/matrix-runs/regular")
}

fn opened(symbol: &str, date: Date) -> Option<StockDay> {
    StockDay::open(&archive(), None, symbol, date).unwrap()
}

#[test]
fn a_listed_stock_opens_with_its_row_and_seconds() {
    let day = opened("M&M", DAY).unwrap();
    assert_eq!(day.symbol(), "M&M");
    let seconds = day.seconds();
    assert!(!seconds.is_empty());
    assert!(seconds.windows(2).all(|pair| pair[0] < pair[1]));
}

#[test]
fn a_symbol_the_file_does_not_list_or_no_name_at_all_opens_nothing() {
    assert!(opened("NOSUCHSTOCK", DAY).is_none());
    assert!(opened("", DAY).is_none());
    assert!(opened(&"X".repeat(LONGEST_SYMBOL + 1), DAY).is_none());
}

#[test]
fn a_day_without_a_stocks_file_opens_nothing() {
    assert!(opened("M&M", date!(2026 - 10 - 28)).is_none());
    let chain_only = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive");
    assert!(
        StockDay::open(&chain_only, None, "M&M", DAY)
            .unwrap()
            .is_none()
    );
}

#[test]
fn its_series_is_the_spot_and_nothing_else() {
    let day = opened("M&M", DAY).unwrap();
    let spot = day.series("spot").unwrap();
    let seconds = day.seconds();
    assert_eq!(spot["from_ts"], seconds[0] * MILLIS);
    assert_eq!(spot["after"].as_array().unwrap().len(), seconds.len());
    assert!(spot["value"].as_array().unwrap().iter().any(Value::is_i64));
    for of in ["vix", "ce", "pe", "straddle", "atm_straddle", "future"] {
        assert_eq!(day.series(of), Err(ONLY_ITS_SPOT), "{of}");
    }
}
