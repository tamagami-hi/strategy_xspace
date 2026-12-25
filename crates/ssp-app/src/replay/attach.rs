use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::catalogue::Sources;
use crate::db::caller::{self, Caller};
use crate::db::freeze_rows::freeze_rows;
use crate::db::tick_sizes::tick_rows;
use crate::db::{holdouts, stock_splits, strategies, tables};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::replays::day_refused;
use crate::http::run_setup::{capital_refused, fill_of, issues_of, saved_document};
use crate::jobs::hold;
use crate::jobs::market::{market_rows, minute_rows};
use crate::replay::attach_candles::Walked;
use crate::replay::attached::{Attached, range_of};
use crate::replay::day::Watched;
use crate::replay::open_day;
use serde::Deserialize;
use serde_json::json;
use ssp_core::adjust::view::run_settings;
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::{Underlying, list_chain_days};
use ssp_core::backtest::expressions::{ChainWarm, chain_warm};
use ssp_core::backtest::matrix::{name, source_kind};
use ssp_core::backtest::prior::{Past, WindowDay};
use ssp_core::backtest::run::{applied, not_applied_events, run_labels};
use ssp_core::backtest::run_source::readable_chain;
use ssp_core::backtest::session::exchange;
use ssp_core::backtest::splits::{Splits, split_labels};
use ssp_core::backtest::vix::{CANONICAL_SOURCE, VixDay};
use ssp_core::calendar::days::{IndexDay, UNTRUSTED_AXIS};
use ssp_core::calendar::market::{Unannualised, sessions_before};
use ssp_core::clock::ClockError;
use ssp_core::results::settings::SpecialSessions;
use ssp_core::results::view::StrategyVersion;
use ssp_core::spec::breakout::{prior_dates, prior_range};
use ssp_core::spec::document::{Document, Underlying as Traded};
use ssp_core::spec::expr_texts::programs;
use ssp_core::spec::read_params::defaults;
use ssp_core::spec::resolve::resolve;
use ssp_core::spec::series::column_of;
use ssp_core::spec::series::columns;
use ssp_core::spec::series::{DataMode, RunData, check_run};
use ssp_core::splits::StockSplit;
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use time::Date;
use uuid::Uuid;

const PER_SECOND_REPLAY: &str = "the strategy cannot run on a per-second replay day as it is";
const MINUTE_REPLAY: &str = "the strategy cannot run on a candle day as its minutes run would not";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AttachBody {
    pub strategy_id: Uuid,
    pub strategy_version: i32,
    pub fill_model: String,
    #[serde(default)]
    pub fill_delay_seconds: Option<i64>,
    pub capital_paise: Option<i64>,
    #[serde(default)]
    pub brokerage_plan_id: Option<i64>,
    #[serde(default)]
    pub include_untrusted_days: bool,
    #[serde(default)]
    pub special_sessions: SpecialSessions,
    #[serde(default)]
    pub bar_timeframe: Option<String>,
    #[serde(default)]
    pub candles: Option<serde_json::Value>,
}

fn refused(path: &str, problem: &str) -> ApiError {
    ApiError::validation(
        "the strategy cannot be attached",
        vec![detail(path, problem)],
    )
}

fn resolved(spec: &serde_json::Value) -> Result<Document, ApiError> {
    let given = saved_document(spec)?;
    resolve(&given, &defaults(&given.parameters))
        .ok_or_else(|| ApiError::internal("a saved version's parameters do not fit their use"))
}

fn trades_another(version: i32, trades: &str, asked: &str) -> ApiError {
    refused(
        "strategy_version",
        &format!("version {version} trades {trades}, and the day asked for is {asked}'s"),
    )
}

fn checked(
    document: &Document,
    (version, run): (i32, RunData),
    watched: &Watched,
) -> Result<(), ApiError> {
    let trades = name(document);
    match watched {
        Watched::Stock(symbol) => {
            let is_stock = matches!(document.underlying, Traded::Stock { .. });
            if !is_stock || trades != symbol {
                return Err(trades_another(version, trades, symbol));
            }
        }
        Watched::Index(underlying) if trades != underlying.name() => {
            return Err(trades_another(version, trades, underlying.name()));
        }
        Watched::Index(_) if source_kind(document).is_some() => {
            return Err(ApiError::unconfigured(
                "a replay reads an index's chain day, and this strategy trades a matrix source",
            ));
        }
        Watched::Index(_) => {}
    }
    let issues = issues_of(&check_run(document, run.0, run.1));
    let words = match run.0 {
        DataMode::PerSecond => PER_SECOND_REPLAY,
        _ => MINUTE_REPLAY,
    };
    match issues.is_empty() {
        true => Ok(()),
        false => Err(ApiError::cannot_run(words, issues)),
    }
}

pub(crate) async fn attached_of(
    state: &AppState,
    signed: &SignedIn,
    asked: &AttachBody,
    (watched, walked): (&Watched, &Walked),
    date: Date,
) -> Result<Attached, ApiError> {
    let pool = state.pool()?;
    let now = state.clock.now();
    let held = hold::current(pool, now).await.map_err(ApiError::internal)?;
    state.replays.hold_switched(held.switched_on);
    if held.holds_work() {
        return Err(ApiError::market_open(held.held_until.map(unix_ms)));
    }
    let caller = Caller::of(signed);
    if !caller::owns_strategy(pool, &caller, asked.strategy_id).await? {
        return Err(ApiError::not_found());
    }
    let locked = holdouts::locked_touching(pool, asked.strategy_id, date, date, None).await?;
    if let Some(locked) = locked {
        return Err(ApiError::holdout_locked(&locked));
    }
    let version = strategies::version(pool, asked.strategy_id, asked.strategy_version).await?;
    let version = version.ok_or_else(ApiError::not_found)?;
    let fill = fill_of(&asked.fill_model, asked.fill_delay_seconds).map_err(|problem| {
        ApiError::validation("the strategy cannot be attached", vec![problem])
    })?;
    let delay = fill.delay_seconds.map(|seconds| seconds.unsigned_abs());
    let model = walked.model(fill.model, delay).map_err(|problem| {
        ApiError::validation("the strategy cannot be attached", vec![problem])
    })?;
    if let Some((path, problem)) = capital_refused(asked.capital_paise) {
        return Err(refused(path, problem));
    }
    let internal = |error: crate::db::tables::TablesError| ApiError::internal(error);
    let plan = match asked.brokerage_plan_id {
        None => None,
        Some(id) => Some(
            tables::brokerage_plan(pool, id)
                .await
                .map_err(internal)?
                .ok_or_else(|| refused("brokerage_plan_id", "no such brokerage plan"))?,
        ),
    };
    let saved = resolved(&version.spec.0)?;
    let document = applied(&saved);
    let holidays = tables::holidays(pool).await.map_err(internal)?;
    let sessions_per_year = exchange(&document)
        .map_err(|_| Unannualised::Unclassified)
        .and_then(|exchange| sessions_before(date, exchange, &holidays));
    checked(&document, (asked.strategy_version, walked.run()), watched)?;
    let rows = stock_splits::rows(pool).await.map_err(internal)?;
    let splits = Splits::new(&document, &rows, &holidays);
    if let Some(reason) = splits.leaves_out(date) {
        let message = reason.message.clone();
        return Err(ApiError::not_backtestable(&message, vec![json!(reason)]));
    }
    let own: Vec<StockSplit> = rows
        .into_iter()
        .filter(|split| split.symbol == name(&document))
        .collect();
    let mut labels = run_labels(model.latency() == 0, &saved);
    labels.extend(split_labels(&own, &[], date));
    let traded = Underlying::from_name(name(&document));
    let expressions = walked.expressions(&document).map_err(ApiError::internal)?;
    let settings = run_settings(&document, asked.special_sessions);
    Ok(Attached {
        document,
        strategy: StrategyVersion {
            strategy_id: asked.strategy_id.to_string(),
            version: asked.strategy_version as u32,
        },
        capital_paise: asked.capital_paise,
        model,
        vix: None,
        prior_range: None,
        prior_refused: Vec::new(),
        sessions: tables::sessions(pool).await.map_err(internal)?,
        holidays,
        lot_sizes: tables::lot_sizes(pool).await.map_err(internal)?,
        charges: tables::charges(pool).await.map_err(internal)?,
        plan,
        freezes: freeze_rows(pool).await.map_err(internal)?,
        ticks: tick_rows(pool).await.map_err(internal)?,
        risk_free_rates: tables::risk_free_rates(pool).await.map_err(internal)?,
        market_rows: state
            .app_data
            .as_deref()
            .zip(traded)
            .map_or_else(Vec::new, |(data, traded)| market_rows(data, traded)),
        minute_rows: state
            .app_data
            .as_deref()
            .zip(traded)
            .map_or_else(Vec::new, |(data, traded)| minute_rows(data, traded)),
        expressions: expressions.map(Mutex::new),
        named_vix: Vec::new(),
        sessions_per_year,
        include_untrusted_days: asked.include_untrusted_days,
        warm: None,
        settings,
        archived_dates: Arc::new(BTreeSet::from([date])),
        labels,
        opening: not_applied_events(&saved, date),
        candle: None,
        splits,
        split_rows: own,
    })
}

pub(crate) fn columns_of(document: &Document) -> Vec<Column> {
    let mut kept: Vec<Column> = columns(document).into_iter().map(column_of).collect();
    let ltp = Column::Price(PriceField::Ltp);
    if !kept.contains(&ltp) {
        kept.push(ltp);
    }
    kept
}

fn day_untrusted(sources: &Sources, underlying: Underlying, date: Date) -> Result<bool, ApiError> {
    let listing = list_chain_days(&sources.archive, Some(underlying));
    let listing = listing.map_err(ApiError::internal)?;
    let found = listing.days.into_iter().find(|day| day.date == date);
    Ok(found
        .map(IndexDay::read)
        .is_some_and(|day| day.axis_untrusted()))
}

pub(crate) fn trusted(opening: &Opening<'_>) -> Result<(), ApiError> {
    if !day_untrusted(opening.sources, opening.underlying, opening.date)? {
        return Ok(());
    }
    let reason = json!({"code": "untrusted_day", "message": UNTRUSTED_AXIS});
    Err(ApiError::not_backtestable(UNTRUSTED_AXIS, vec![reason]))
}

pub(crate) fn archived_dates(opening: &Opening<'_>) -> Result<Arc<BTreeSet<Date>>, ApiError> {
    let listing = list_chain_days(&opening.sources.archive, None).map_err(ApiError::internal)?;
    let dates = listing.days.iter().map(|day| day.date);
    Ok(Arc::new(dates.collect()))
}

pub(crate) struct Opening<'a> {
    pub(crate) sources: &'a Sources,
    pub(crate) cache: Option<PathBuf>,
    pub(crate) underlying: Underlying,
    pub(crate) date: Date,
}

fn absent_or_failed<T>(opened: Result<Option<T>, ClockError>) -> Result<Option<T>, ApiError> {
    match opened {
        Ok(day) => Ok(day),
        Err(error) if error.is_failure() => Err(day_refused(&error)),
        Err(_) => Ok(None),
    }
}

fn opened_day(
    opening: &Opening<'_>,
    date: Date,
    columns: Vec<Column>,
) -> Result<Option<DayColumns>, ApiError> {
    let cache = opening.cache.clone();
    let day = open_day(opening.sources, cache, opening.underlying, date, columns);
    Ok(absent_or_failed(day)?.filter(|day| !day.is_empty()))
}

fn usable_day(
    opening: &Opening<'_>,
    attached: &Attached,
    date: Date,
) -> Result<Option<DayColumns>, ApiError> {
    let (archive, untrusted) = (&opening.sources.archive, attached.include_untrusted_days);
    if !readable_chain(archive, opening.underlying, date, untrusted) {
        return Ok(None);
    }
    opened_day(opening, date, columns_of(&attached.document))
}

pub(crate) fn prior_of(opening: &Opening<'_>, attached: &Attached) -> Result<Past, ApiError> {
    let document = &attached.document;
    let mut past = Past::default();
    for date in prior_dates(document, &attached.archived_dates, opening.date) {
        let read = match usable_day(opening, attached, date)? {
            None => WindowDay::Read(None),
            Some(day) => {
                let day = Arc::new(day);
                range_of(attached, &day).map_err(ApiError::internal)?
            }
        };
        past.read(date, read);
    }
    Ok(past)
}

pub(crate) fn with_past(mut attached: Attached, past: Past) -> Attached {
    attached.prior_range = prior_range(&attached.document, &past.ranges);
    attached.prior_refused = past.refused;
    attached
}

pub(crate) fn vix_day(
    opening: &Opening<'_>,
    source: Underlying,
) -> Result<Option<Arc<DayColumns>>, ApiError> {
    let cache = opening.cache.clone();
    let ltp = vec![Column::Price(PriceField::Ltp)];
    let day = open_day(opening.sources, cache, source, opening.date, ltp);
    Ok(absent_or_failed(day)?.map(Arc::new))
}

pub(crate) fn own_vix(document: &Document) -> &str {
    let origin = document.filters.vix.as_ref();
    let origin = origin.and_then(|vix| vix.origin.as_deref());
    origin.unwrap_or(CANONICAL_SOURCE)
}

pub(crate) fn vix_of(
    opening: &Opening<'_>,
    document: &Document,
) -> Result<Option<Arc<DayColumns>>, ApiError> {
    match Underlying::from_name(own_vix(document)) {
        Some(source) if opening.underlying != source => vix_day(opening, source),
        _ => Ok(None),
    }
}

pub(crate) fn named_vix_of(
    opening: &Opening<'_>,
    document: &Document,
) -> Result<Vec<(String, VixDay)>, ApiError> {
    let every = programs(document);
    let origins = every.iter().flat_map(|program| program.vix_origins());
    let named = origins.map(|origin| origin.as_deref().unwrap_or(CANONICAL_SOURCE));
    let names: BTreeSet<&str> = named.filter(|name| *name != own_vix(document)).collect();
    names
        .into_iter()
        .map(|name| {
            let day = match Underlying::from_name(name) {
                Some(source) => vix_day(opening, source)?,
                None => None,
            };
            Ok((name.to_string(), VixDay::of(day)))
        })
        .collect()
}

pub(crate) fn warm_of(
    opening: &Opening<'_>,
    attached: &Attached,
) -> Result<Option<ChainWarm>, ApiError> {
    let needs = attached.expressions.as_ref().is_some_and(|state| {
        let held = state.lock().unwrap_or_else(PoisonError::into_inner);
        held.needs_warm_up()
    });
    if !needs {
        return Ok(None);
    }
    let archive = &opening.sources.archive;
    let (underlying, before) = (opening.underlying, opening.date);
    let untrusted = attached.include_untrusted_days;
    let warm = chain_warm(archive, underlying, &attached.document, before, untrusted);
    warm.map(Some).map_err(ApiError::internal)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/attach.rs"]
mod tests;
