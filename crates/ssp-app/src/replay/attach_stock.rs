use crate::catalogue::Sources;
use crate::http::error::ApiError;
use crate::http::replays::day_refused;
use crate::replay::attach::{Opening, named_vix_of, own_vix, vix_day, with_past};
use crate::replay::attach_candles::day_not_backtestable;
use crate::replay::attached::{Attached, range_of};
use crate::replay::step_day::Warm;
use crate::replay::stock::{STOCKS, StockDay};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use ssp_core::backtest::expressions::{warm_dates_before, warm_sources_at};
use ssp_core::backtest::matrix::{archived_dates, day_sources};
use ssp_core::backtest::prior::{Past, WindowDay};
use ssp_core::backtest::splits::unread;
use ssp_core::backtest::vix::CANONICAL_SOURCE;
use ssp_core::clock::sources::Sources as DaySources;
use ssp_core::spec::breakout::prior_dates;
use std::path::PathBuf;
use std::sync::{Arc, PoisonError};
use time::Date;

pub(crate) struct StockOpening<'a> {
    pub(crate) sources: &'a Sources,
    pub(crate) store: Option<(PathBuf, usize)>,
    pub(crate) cache: Option<PathBuf>,
    pub(crate) symbol: &'a str,
    pub(crate) date: Date,
}

type StockOpened = (Option<StockDay>, Option<Attached>);

fn with_ltp(mut sources: DaySources) -> DaySources {
    let ltp = Column::Price(PriceField::Ltp);
    for matrix in &mut sources.matrices {
        if !matrix.columns.contains(&ltp) {
            matrix.columns.push(ltp);
        }
    }
    sources
}

fn opened(
    opening: &StockOpening<'_>,
    sources: DaySources,
    date: Date,
) -> Result<Option<StockDay>, ApiError> {
    let store = opening.store.clone();
    StockDay::open_from(sources, store, opening.symbol, date).map_err(|error| day_refused(&error))
}

fn prior_of(
    opening: &StockOpening<'_>,
    attached: &Attached,
    sources: &DaySources,
) -> Result<Past, ApiError> {
    let document = &attached.document;
    let mut past = Past::default();
    let split = attached.splits.unread_before(opening.date);
    for date in prior_dates(document, &attached.archived_dates, opening.date) {
        if let Some(split) = split.filter(|split| date < split.first_day) {
            past.read(date, WindowDay::NotBacktestable(vec![unread(split)]));
            continue;
        }
        let read = match opened(opening, sources.clone(), date)? {
            None => WindowDay::Read(None),
            Some(day) => range_of(attached, &day.days()).map_err(ApiError::internal)?,
        };
        past.read(date, read);
    }
    Ok(past)
}

fn warm_of(opening: &StockOpening<'_>, attached: &Attached) -> Result<Option<Warm>, ApiError> {
    let needs = attached.expressions.as_ref().is_some_and(|state| {
        let held = state.lock().unwrap_or_else(PoisonError::into_inner);
        held.needs_warm_up()
    });
    if !needs {
        return Ok(None);
    }
    let archive = &opening.sources.archive;
    let documents = std::slice::from_ref(&attached.document);
    let source = warm_sources_at(archive, documents).map_err(ApiError::internal)?;
    let mut dates = warm_dates_before(archive, &attached.document, opening.date, false)
        .map_err(ApiError::internal)?;
    if let Some(split) = attached.splits.unread_before(opening.date) {
        dates.retain(|date| *date >= split.first_day);
    }
    Ok(Some(Warm::Sources { source, dates }))
}

fn chain_opening<'a>(opening: &StockOpening<'a>) -> Option<Opening<'a>> {
    Some(Opening {
        sources: opening.sources,
        cache: opening.cache.clone(),
        underlying: Underlying::from_name(CANONICAL_SOURCE)?,
        date: opening.date,
    })
}

pub(crate) fn stock_day_with(
    opening: &StockOpening<'_>,
    attached: Option<Attached>,
) -> Result<StockOpened, ApiError> {
    let archive = &opening.sources.archive;
    let Some(mut attached) = attached else {
        let day = StockDay::open(archive, opening.store.clone(), opening.symbol, opening.date);
        return Ok((day.map_err(|error| day_refused(&error))?, None));
    };
    let documents = std::slice::from_ref(&attached.document);
    let sources = with_ltp(day_sources(archive, documents).map_err(ApiError::internal)?);
    let day = opened(opening, sources.clone(), opening.date)?;
    let refuses = |day: &StockDay| attached.splits.refuses(&attached.document, &day.days());
    if let Some(unscaled) = day.as_ref().and_then(refuses) {
        return Err(day_not_backtestable(&[unscaled.into()]));
    }
    attached.archived_dates =
        Arc::new(archived_dates(archive, STOCKS).map_err(ApiError::internal)?);
    let past = prior_of(opening, &attached, &sources)?;
    let mut attached = with_past(attached, past);
    if let Some(chains) = chain_opening(opening) {
        let own = Underlying::from_name(own_vix(&attached.document));
        attached.vix = match own {
            Some(source) => vix_day(&chains, source)?,
            None => None,
        };
        attached.named_vix = named_vix_of(&chains, &attached.document)?;
    }
    attached.warm = warm_of(opening, &attached)?;
    Ok((day, Some(attached)))
}
