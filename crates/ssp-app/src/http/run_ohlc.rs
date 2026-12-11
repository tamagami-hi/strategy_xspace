use crate::auth::login::detail;
use crate::http::AppState;
use crate::http::candle_days::{CATALOGUE_UNBUILT, candle_root};
use crate::http::error::{ApiError, Detail};
use crate::run_candles::{IV, IV_NAMES, RunCandles};
use serde_json::{Value, json};
use ssp_core::backtest::matrix;
use ssp_core::candles::calendar::index_days;
use ssp_core::catalogue::build::Query;
use ssp_core::catalogue::object::Catalogue;
use ssp_core::expr::Program;
use ssp_core::spec::document::{Document, StrategyType, Underlying};
use ssp_core::spec::expr_texts::programs;
use ssp_core::spec::series::{BarTimeframe, DataMode};
use time::Date;
use uuid::Uuid;

const CANDLES: &str = "candles";
const LATER: &str = "waits on C1's later tasks";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    Run,
    Sweep,
    WalkForward,
    Spend(Uuid),
}

impl Purpose {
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
        (None | Some(_), _) => return None,
    };
    if mode != DataMode::Ohlc {
        problems.push(detail(CANDLES, "only an ohlc run takes candles"));
        return None;
    }
    RunCandles::parse(given)
        .map_err(|refused| {
            let at = |member: &str| format!("{CANDLES}.{member}");
            problems.extend(
                refused
                    .iter()
                    .map(|refusal| detail(&at(refusal.member), refusal.problem)),
            );
        })
        .ok()
}

pub(crate) fn refused_on_candles(
    state: &AppState,
    document: &Document,
    candles: Option<RunCandles>,
    timeframe: Option<BarTimeframe>,
) -> Result<(), ApiError> {
    let candles = candles.ok_or_else(|| ApiError::internal("an ohlc run came without candles"))?;
    if candles.iv.is_none() && programs(document).iter().any(Program::reads_atm_iv) {
        let problem = format!("the document reads atm_iv, so the run names its form: {IV_NAMES}");
        let refused = vec![detail(&format!("{CANDLES}.{IV}"), &problem)];
        return Err(ApiError::validation("the run is refused", refused));
    }
    candle_root(state)?;
    if timeframe != Some(BarTimeframe::M1) {
        let named = timeframe.map_or("none", BarTimeframe::name);
        return Err(ApiError::unconfigured(format!(
            "an ohlc run reads 1m candles; bar_timeframe {named} {LATER}"
        )));
    }
    if let Underlying::Stock { symbol } = &document.underlying {
        return Err(ApiError::unconfigured(format!(
            "a stock strategy ({symbol}) on candles {LATER}"
        )));
    }
    if document.strategy_type != StrategyType::Intraday {
        return Err(ApiError::unconfigured(format!(
            "an ohlc run is intraday; a BTST or positional strategy {LATER}"
        )));
    }
    Ok(())
}

pub(crate) async fn candle_trading_days(
    state: &AppState,
    document: &Document,
    (from, to): (Date, Date),
) -> Result<Vec<Date>, ApiError> {
    let root = candle_root(state)?;
    let name = matrix::name(document).to_string();
    let calendar = tokio::task::spawn_blocking(move || index_days(&root, &name))
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;
    let chain = calendar.days.iter().filter(|day| day.chain);
    let dates = chain.map(|day| day.date);
    Ok(dates.filter(|date| (from..=to).contains(date)).collect())
}

pub(crate) async fn candle_catalogue(
    state: &AppState,
    document: &Document,
    query: Query,
) -> Result<Catalogue, ApiError> {
    let root = candle_root(state)?;
    let catalogues = state.catalogues.clone();
    let name = matrix::name(document).to_string();
    let answered = tokio::task::spawn_blocking(move || catalogues.on_candles(&root, &name, &query))
        .await
        .map_err(ApiError::internal)?;
    let answered = answered.ok_or_else(|| ApiError::unconfigured(CATALOGUE_UNBUILT))?;
    answered.map_err(|message| {
        let issue =
            json!({ "path": "/underlying/name", "problem": "E_UNDERLYING", "message": message });
        ApiError::cannot_run("the strategy cannot run as asked", vec![issue])
    })
}
