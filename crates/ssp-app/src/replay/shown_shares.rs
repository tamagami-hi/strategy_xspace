use crate::db::{stock_splits, strategies, tables};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::replay::attach::AttachBody;
use ssp_core::backtest::scaled_days::put_back_words;
use ssp_core::backtest::splits::reads_derivatives;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::candles::share_scale::{ScaleTables, ShareScale};
use ssp_core::spec::read_alone::read_alone;
use ssp_core::splits::StockSplit;
use ssp_core::tables::{HolidayRow, RiskFreeRateRow};
use std::path::Path;
use time::Date;

pub(crate) struct ShownShares {
    symbol: String,
    date: Date,
    rows: Vec<StockSplit>,
    rates: Vec<RiskFreeRateRow>,
    holidays: Vec<HolidayRow>,
    as_held: bool,
}

async fn trades_shares_alone(state: &AppState, asked: &AttachBody) -> Result<bool, ApiError> {
    let pool = state.pool()?;
    let version = strategies::version(pool, asked.strategy_id, asked.strategy_version).await?;
    let document = version.and_then(|version| read_alone(&version.spec.0.to_string()).document);
    Ok(document.is_some_and(|document| !reads_derivatives(&document)))
}

pub(crate) async fn shown_shares(
    state: &AppState,
    (symbol, date): (&str, Date),
    strategy: Option<&AttachBody>,
) -> Result<ShownShares, ApiError> {
    let pool = state.pool()?;
    let internal = ApiError::internal;
    let rows = stock_splits::rows(pool).await.map_err(internal)?;
    let own = rows
        .into_iter()
        .filter(|split| split.confirmed && split.symbol == symbol);
    let rows: Vec<StockSplit> = own.collect();
    let as_held = match strategy.filter(|_| !rows.is_empty()) {
        Some(asked) => trades_shares_alone(state, asked).await?,
        None => false,
    };
    Ok(ShownShares {
        symbol: symbol.to_string(),
        date,
        rows,
        rates: tables::risk_free_rates(pool).await.map_err(internal)?,
        holidays: tables::holidays(pool).await.map_err(internal)?,
        as_held,
    })
}

impl ShownShares {
    pub(crate) fn scale(&self, root: &Path) -> Option<ShareScale> {
        let tables = ScaleTables {
            rates: &self.rates,
            holidays: &self.holidays,
        };
        ShareScale::of(root, &self.symbol, &self.rows, tables).filter(|_| !self.as_held)
    }

    pub(crate) fn words(&self, day: &CandleReplayDay) -> Option<String> {
        if self.as_held {
            let next = self.rows.iter().find(|split| self.date < split.first_day)?;
            return Some(next.before(
                "its share prices are shown as they are held, as a strategy of the shares alone reads them",
            ));
        }
        match day.share_scale() {
            Ok(scale) => put_back_words(&self.rows, self.date, &scale?.traded),
            Err(why) => Some(format!(
                "{why}; its share prices are shown as they are held"
            )),
        }
    }
}
