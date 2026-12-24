use crate::auth::login::detail;
use crate::http::error::ApiError;
use serde_json::{Value, json};
use ssp_core::candles::calendar::chain_days_at;
use ssp_core::candles::names::Timeframe;
use ssp_core::spec::series::BarTimeframe;
use std::path::Path;

pub(crate) const COARSE_DAYS: &str = "coarse_days";
const TIMEFRAMES: &str = "a run's bar timeframe: 1m, 3m, 5m, 10m, 15m, 30m or 60m";

pub(crate) fn timeframe_asked(asked: Option<&str>) -> Result<Option<Timeframe>, ApiError> {
    let Some(name) = asked else {
        return Ok(None);
    };
    let found = BarTimeframe::from_name(name).and_then(Timeframe::of_bar);
    found.map(Some).ok_or_else(|| {
        let refused = vec![detail("timeframe", TIMEFRAMES)];
        ApiError::validation("the request is refused", refused)
    })
}

pub(crate) fn coarse_days(root: &Path, name: &str, timeframe: Timeframe) -> Vec<String> {
    let read_from = chain_days_at(root, name, timeframe).unwrap_or_default();
    let own = read_from
        .into_iter()
        .filter(|(_, folder)| *folder != Timeframe::MINUTE);
    own.map(|(date, _)| date.to_string()).collect()
}

pub(crate) fn with_coarse(mut answer: Value, days: Option<Vec<String>>) -> Value {
    if let Some(days) = days {
        answer[COARSE_DAYS] = json!(days);
    }
    answer
}
