use super::*;
use crate::gate::Gate;
use crate::http::tests::{fetch, state, with_session};
use crate::limits::{LimitSettings, TARGETS};
use ssp_core::feed::candle_files::CandleFiles;
use std::path::Path;
use std::sync::Arc;

const PAGE: usize = 4_096;
const DAY: &str = "/api/feed/v1/candles?key=OPT:NFO:NIFTY:2026-11-03:2420000:CE&key=IDX:NSE:NIFTY&timeframe=1m&from=2026-10-29&to=2026-10-30";

async fn rows_of(path: &str) -> Vec<serde_json::Value> {
    let small = LimitSettings {
        page_bytes: PAGE,
        ..TARGETS
    };
    let mut state = with_session(state(Gate::Development("consumer".to_string()), small));
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/OHLC");
    state.candles = Some(Arc::new(CandleFiles { root }));
    let (_, body) = fetch(state, path).await;
    assert_eq!(body["meta"]["truncated_at"], "limit", "{body}");
    body["data"].as_array().unwrap().clone()
}

#[tokio::test]
async fn a_page_counts_each_rows_cells_so_one_with_greeks_is_shorter() {
    let plain = rows_of(DAY).await.len();
    let priced = rows_of(&format!("{DAY}&greeks=1")).await.len();
    assert!(priced < plain, "{priced} rows with greeks, {plain} without");
    for (rows, greeks) in [(plain, false), (priced, true)] {
        let shape = Shape {
            files: true,
            greeks,
            day: false,
        };
        let row = size_of::<CandleRow>()
            + size_of::<TableRow>()
            + columns(&shape).len() * size_of::<Cell>();
        assert!((rows - 1) * row < PAGE, "{rows} rows of {row} bytes");
    }
}
