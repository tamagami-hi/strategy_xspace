use crate::http::error::ApiError;
use crate::http::rows;
use crate::http::run_files::RunFiles;
use serde_json::Value;
use ssp_core::backtest::left_out::{left_out_fills, left_out_trades};
use ssp_core::results::view::ViewTrade;
use std::collections::BTreeSet;

fn left_out(files: &RunFiles<'_>) -> Result<BTreeSet<u32>, ApiError> {
    let cycles = files.left_out().map_err(ApiError::internal)?;
    Ok(left_out_trades(cycles))
}

pub(crate) fn gone_fills(files: &RunFiles<'_>) -> Result<BTreeSet<u32>, ApiError> {
    let left_out = left_out(files)?;
    if left_out.is_empty() {
        return Ok(left_out);
    }
    let trades = files.stored_trades().map_err(ApiError::internal)?;
    Ok(left_out_fills(&trades, &left_out))
}

pub(crate) fn left_out_rows(files: &RunFiles<'_>) -> Result<Vec<Value>, ApiError> {
    let left_out = left_out(files)?;
    if left_out.is_empty() {
        return Ok(Vec::new());
    }
    let trades = files.stored_trades().map_err(ApiError::internal)?;
    let own = trades
        .into_iter()
        .filter(|trade| left_out.contains(&trade.trade_id));
    let shown = own.map(|trade| ViewTrade {
        trade,
        pct_slippage: None,
    });
    Ok(shown.map(|viewed| rows::trade(&viewed)).collect())
}
