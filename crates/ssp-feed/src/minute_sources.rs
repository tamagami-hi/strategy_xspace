use crate::db::source_days;
use crate::http::FeedState;
use crate::http::Tables;
use crate::refresh::{Listing, catalogue_object};
use crate::stock_lists::StockLists;
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_core::candles::calendar::{
    StockDerivativeDays, chain_underlyings, index_days, stock_derivative_days,
};
use ssp_core::catalogue::build::Query;
use ssp_core::catalogue::sources::{stock_minutes, with_minutes, with_stock_minutes};
use ssp_core::feed::FeedError;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, PoisonError};
use time::Date;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MinuteSources {
    pub chains: BTreeMap<String, BTreeSet<Date>>,
    pub stocks: BTreeMap<String, StockDerivativeDays>,
}

pub fn walk_minutes(root: &Path, stocks: &BTreeSet<String>) -> MinuteSources {
    let chains = chain_underlyings(root)
        .into_iter()
        .map(|name| {
            let calendar = index_days(root, &name).unwrap_or_default();
            let dates = calendar
                .days
                .iter()
                .filter(|day| day.chain)
                .map(|day| day.date)
                .collect();
            (name, dates)
        })
        .collect();
    let stocks = stocks
        .iter()
        .filter_map(|name| Some((name.clone(), stock_derivative_days(root, name).ok()?)))
        .filter(|(_, days)| !days.chain.is_empty() || !days.futures.is_empty())
        .collect();
    MinuteSources { chains, stocks }
}

pub async fn refresh_minutes(state: &FeedState, pool: &PgPool) -> anyhow::Result<()> {
    let Some(files) = state.candles.clone() else {
        return Ok(());
    };
    let stocks = source_days::every_equity_stock(pool).await?;
    let walked = tokio::task::spawn_blocking(move || walk_minutes(&files.root, &stocks)).await?;
    *state
        .lists
        .minutes
        .write()
        .unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(walked));
    Ok(())
}

pub fn minute_catalogue(
    (listing, tables): (&Listing, &Tables),
    (root, minutes, stocks): (Option<&Path>, Option<&MinuteSources>, &StockLists),
    query: &Query,
) -> Result<Value, FeedError> {
    let mut built = catalogue_object(listing, tables, query);
    let (Some(root), Some(minutes)) = (root, minutes) else {
        return serde_json::to_value(built).map_err(|error| FeedError::Internal(error.to_string()));
    };
    let held = |dates: &BTreeSet<Date>| dates.iter().any(|date| query.holds(*date));
    let indices: Vec<String> = minutes
        .chains
        .iter()
        .filter(|(_, dates)| held(dates))
        .map(|(name, _)| name.clone())
        .collect();
    with_minutes(&mut built, &indices);
    let none = StockDerivativeDays::default();
    let names = stocks.read().listed_where(|date| query.holds(date));
    let listed: Vec<_> = names
        .iter()
        .map(|name| {
            let days = minutes.stocks.get(name).unwrap_or(&none);
            stock_minutes(name, days, |date| query.holds(date))
        })
        .collect();
    with_stock_minutes(&mut built, &listed);
    let mut answer =
        serde_json::to_value(built).map_err(|error| FeedError::Internal(error.to_string()))?;
    answer["equity_days_unread"] = json!(stocks.unread(root));
    Ok(answer)
}
