use super::*;
use std::path::PathBuf;
use time::macros::date;

const DATE: Date = date!(2026 - 10 - 29);

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/OHLC")
}

fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

async fn opened_within(budget: usize) -> Result<Value, ApiError> {
    let read = || CandleReplayDay::open_index_read(&root(), nifty(), DATE, &LAST_PRICES);
    let opened = candle_day(Watched::Index(nifty()), budget, read).await;
    opened.map(|(_, candles, _)| candles)
}

#[tokio::test]
async fn a_candle_day_over_the_day_budget_is_refused_naming_its_bytes_and_the_budget() {
    let day = CandleReplayDay::open_index(&root(), nifty(), DATE, &LAST_PRICES).unwrap();
    assert!(day.futures().is_ok());
    let bytes = day.heap_bytes();
    let refused = opened_within(bytes - 1).await.unwrap_err();
    assert_eq!(refused.status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(
        refused.message,
        format!(
            "the day needs {bytes} bytes, more than a replay's {}",
            bytes - 1
        )
    );
    assert!(opened_within(bytes).await.is_ok());
    assert!(bytes <= DAY_BUDGET_BYTES);
}
