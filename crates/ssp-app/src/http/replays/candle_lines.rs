use super::iv::read_alone;
use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::replay::candle_lines::{CandleLine, candle_iv_view, candle_vwap_view};
use serde_json::Value;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::market_table::minutes::Pricing;
use std::sync::Arc;

pub(super) async fn candle_line_series(
    state: &AppState,
    day: Arc<CandleReplayDay>,
    line: CandleLine,
) -> Result<Value, ApiError> {
    let of = match line {
        CandleLine::Vwap(asked) => {
            return read_alone(move || candle_vwap_view(&day, asked)).await;
        }
        CandleLine::Iv(of) => of,
    };
    let pool = state.pool()?;
    let rates = tables::risk_free_rates(pool)
        .await
        .map_err(ApiError::internal)?;
    let sessions = tables::sessions(pool).await.map_err(ApiError::internal)?;
    read_alone(move || {
        let pricing = Pricing {
            rates: &rates,
            sessions: &sessions,
        };
        candle_iv_view(&day, of, pricing)
    })
    .await
}
