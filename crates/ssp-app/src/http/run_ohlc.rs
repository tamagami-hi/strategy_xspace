use crate::auth::login::detail;
use crate::http::AppState;
use crate::http::candle_days::{CATALOGUE_UNBUILT, candle_root};
use crate::http::error::{ApiError, Detail};
use crate::http::run_setup::backed_by;
use crate::run_candles::{IV, IV_NAMES, PREFER, RunCandles};
use serde_json::{Value, json};
use ssp_core::backtest::{
    candle_timeframe, refused_at_timeframe, refused_in_hybrid, refused_on_candle_files,
    refused_on_its_underlying, stock_candle_dates,
};
use ssp_core::candles::calendar::index_days_at;
use ssp_core::candles::names::Timeframe;
use ssp_core::catalogue::build::Query;
use ssp_core::catalogue::object::Catalogue;
use ssp_core::expr::Program;
use ssp_core::spec::document::{Document, Underlying};
use ssp_core::spec::expr_texts::programs;
use ssp_core::spec::series::{BarTimeframe, DataMode};
use time::Date;
use uuid::Uuid;

const CANDLES: &str = "candles";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    Run,
    Sweep,
    WalkForward,
    Spend(Uuid),
}

impl Purpose {
    fn named(self) -> Option<&'static str> {
        match self {
            Self::Run => None,
            Self::Sweep => Some("sweep"),
            Self::WalkForward => Some("walk-forward"),
            Self::Spend(_) => Some("hold-out"),
        }
    }

    pub(crate) fn spending(self) -> Option<Uuid> {
        match self {
            Self::Spend(holdout) => Some(holdout),
            Self::Run | Self::Sweep | Self::WalkForward => None,
        }
    }
}

pub(crate) fn candles_asked(
    given: Option<&Value>,
    mode: Option<DataMode>,
    problems: &mut Vec<Detail>,
) -> Option<RunCandles> {
    let (given, mode) = match (given, mode) {
        (Some(given), Some(mode)) => (given, mode),
        (None, Some(DataMode::Ohlc)) => {
            let problem = "an ohlc run takes candles: path, slippage_paise and iv";
            problems.push(detail(CANDLES, problem));
            return None;
        }
        (None, Some(DataMode::Hybrid)) => {
            let problem = "a hybrid run takes candles for the days the archive lacks: path, slippage_paise and iv";
            problems.push(detail(CANDLES, problem));
            return None;
        }
        (None | Some(_), _) => return None,
    };
    if mode == DataMode::PerSecond {
        problems.push(detail(
            CANDLES,
            "only an ohlc or a hybrid run takes candles",
        ));
        return None;
    }
    let at = |member: &str| format!("{CANDLES}.{member}");
    let parsed = RunCandles::parse(given)
        .map_err(|refused| {
            problems.extend(
                refused
                    .iter()
                    .map(|refusal| detail(&at(refusal.member), refusal.problem)),
            );
        })
        .ok()?;
    let misplaced = match (mode, parsed.prefer) {
        (DataMode::Hybrid, None) => Some(
            "a hybrid run names the type that comes first on a day both sources hold: seconds or minutes (PRJ-17)",
        ),
        (DataMode::Ohlc, Some(_)) => Some("only a hybrid run takes prefer"),
        _ => None,
    };
    match misplaced {
        Some(problem) => {
            problems.push(detail(&at(PREFER), problem));
            None
        }
        None => Some(parsed),
    }
}

pub(crate) fn refused_on_candles(
    state: &AppState,
    document: &Document,
    candles: Option<RunCandles>,
    timeframe: Option<BarTimeframe>,
) -> Result<(), ApiError> {
    let candles =
        candles.ok_or_else(|| ApiError::internal("a run on candles came without them"))?;
    if candles.iv.is_none() && programs(document).iter().any(Program::reads_atm_iv) {
        let problem = format!("the document reads atm_iv, so the run names its form: {IV_NAMES}");
        let refused = vec![detail(&format!("{CANDLES}.{IV}"), &problem)];
        return Err(ApiError::validation("the run is refused", refused));
    }
    let root = candle_root(state)?;
    timeframe_of(timeframe)?;
    if let Some(refusal) = refused_at_timeframe(document, timeframe) {
        return Err(ApiError::unconfigured(refusal));
    }
    let refused = refused_on_its_underlying(document, timeframe)
        .or_else(|| refused_on_candle_files(&root, document));
    match refused {
        Some(refusal) => Err(ApiError::unconfigured(refusal)),
        None => Ok(()),
    }
}

fn timeframe_of(bar: Option<BarTimeframe>) -> Result<Timeframe, ApiError> {
    candle_timeframe(bar).map_err(|refused| ApiError::unconfigured(refused.to_string()))
}

pub(crate) async fn candle_trading_days(
    state: &AppState,
    document: &Document,
    bar: Option<BarTimeframe>,
    (from, to): (Date, Date),
) -> Result<Vec<Date>, ApiError> {
    let root = candle_root(state)?;
    let timeframe = timeframe_of(bar)?;
    let document = document.clone();
    let dates = tokio::task::spawn_blocking(move || match &document.underlying {
        Underlying::Stock { symbol } => stock_candle_dates(&root, &document, symbol)
            .map(|dates| dates.into_iter().collect::<Vec<_>>())
            .map_err(ApiError::internal),
        Underlying::Index { name } => index_days_at(&root, name, timeframe)
            .map(|calendar| {
                let chain = calendar.days.iter().filter(|day| day.chain);
                chain.map(|day| day.date).collect()
            })
            .map_err(ApiError::internal),
    })
    .await
    .map_err(ApiError::internal)??;
    Ok(dates
        .into_iter()
        .filter(|date| (from..=to).contains(date))
        .collect())
}

pub(crate) async fn candle_catalogue(
    state: &AppState,
    document: &Document,
    bar: Option<BarTimeframe>,
    query: Query,
) -> Result<Catalogue, ApiError> {
    let root = candle_root(state)?;
    let timeframe = timeframe_of(bar)?;
    let catalogues = state.catalogues.clone();
    let traded = document.underlying.clone();
    let answered = tokio::task::spawn_blocking(move || {
        catalogues.on_candles((&root, timeframe), &traded, &query)
    })
    .await
    .map_err(ApiError::internal)?;
    let answered = answered.ok_or_else(|| ApiError::unconfigured(CATALOGUE_UNBUILT))?;
    answered.map_err(|message| {
        let issue =
            json!({ "path": "/underlying/name", "problem": "E_UNDERLYING", "message": message });
        ApiError::cannot_run("the strategy cannot run as asked", vec![issue])
    })
}

pub(crate) fn refused_in_a_hybrid(
    state: &AppState,
    document: &Document,
    asked: (Option<RunCandles>, Option<BarTimeframe>),
    purpose: Purpose,
) -> Result<(), ApiError> {
    if let Some(kind) = purpose.named() {
        return Err(ApiError::unconfigured(format!(
            "a hybrid {kind} is not built: a hybrid run walks one range on its own (ENG-12), and how a {kind} spends its days across the archive and the candles is not settled"
        )));
    }
    let (candles, timeframe) = asked;
    refused_on_candles(state, document, candles, timeframe)?;
    match refused_in_hybrid(document) {
        Some(refusal) => Err(ApiError::unconfigured(refusal)),
        None => Ok(()),
    }
}

pub(crate) async fn hybrid_backed(
    state: &AppState,
    document: &Document,
    bar: Option<BarTimeframe>,
    query: Query,
) -> Result<(), ApiError> {
    let seconds = state
        .catalogues
        .answer(&query)
        .map(|catalogue| backed_by(document, &catalogue));
    let minutes = async {
        candle_catalogue(state, document, bar, query)
            .await
            .and_then(|catalogue| backed_by(document, &catalogue))
    };
    match seconds {
        Some(Ok(())) => Ok(()),
        Some(Err(refused)) => minutes.await.map_err(|_| refused),
        None => minutes.await,
    }
}
