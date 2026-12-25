use crate::auth::login::detail;
use crate::http::AppState;
use crate::http::candle_days::candle_root;
use crate::http::error::{ApiError, Detail};
use crate::jobs::lot_refresh::KEPT_FOLDER;
use crate::replay::attach::AttachBody;
use crate::replay::attached::Attached;
use crate::replay::step_day::{CandleStep, Warm};
use crate::run_candles::{PREFER, RunCandles};
use serde_json::json;
use ssp_core::backtest::RunError;
use ssp_core::backtest::candle_replay::{MinuteAsk, minute_day};
use ssp_core::backtest::input::FillModel;
use ssp_core::candles::replay_day::ReadChain;
use ssp_core::catalogue::object::Reason;
use ssp_core::sim::fill::Model;
use ssp_core::spec::document::Document;
use ssp_core::spec::expressions::Expressions;
use ssp_core::spec::series::{BarTimeframe, DataMode, RunData};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::Date;

const BAR: &str = "bar_timeframe";
const CANDLES: &str = "candles";
const SECONDS_ONLY: &str =
    "only a candle day's strategy takes it: an archive day is walked per second";
const BARS: &str = "1m, 3m, 5m, 10m, 15m, 30m or 60m, as the run's";
const NO_PREFER: &str = "a candle day is walked on its minutes alone, so it takes no prefer";
const NEXT_BAR_OPEN: &str =
    "next_bar_open: a candle day fills at the next frame, as its minutes run does (SIM-28)";
const NOT_BACKTESTABLE: &str = "the day cannot back the strategy";
const PER_SECOND: &str = "next_touch, same_touch or ltp";

pub(crate) enum Walked {
    Seconds,
    Minutes(BarTimeframe, RunCandles),
}

impl Walked {
    pub(crate) fn run(&self) -> RunData {
        match self {
            Self::Seconds => (DataMode::PerSecond, None),
            Self::Minutes(bar, _) => (DataMode::Ohlc, Some(*bar)),
        }
    }

    pub(crate) fn model(&self, named: &str, delay: Option<u32>) -> Result<Model, Detail> {
        let model = FillModel::from_name(named);
        let walked = match self {
            Self::Seconds => model.and_then(|model| model.per_second(delay).ok()),
            Self::Minutes(_, candles) => {
                model.and_then(|model| model.on_candles(candles.slippage_paise).ok())
            }
        };
        let words = match self {
            Self::Seconds => PER_SECOND,
            Self::Minutes(..) => NEXT_BAR_OPEN,
        };
        walked.ok_or_else(|| detail("fill_model", words))
    }

    pub(crate) fn expressions(&self, document: &Document) -> Result<Option<Expressions>, String> {
        match self {
            Self::Seconds => Expressions::of(document),
            Self::Minutes(..) => Expressions::of_run(document, self.run()),
        }
    }
}

pub(crate) fn day_not_backtestable(reasons: &[Reason]) -> ApiError {
    let first = reasons.first();
    let message = first.map_or(NOT_BACKTESTABLE, |reason| reason.message.as_str());
    let details = reasons.iter().map(|reason| json!(reason)).collect();
    ApiError::not_backtestable(message, details)
}

fn refused(problems: Vec<Detail>) -> ApiError {
    ApiError::validation("the strategy cannot be attached", problems)
}

pub(crate) fn seconds_only(asked: &AttachBody) -> Result<Walked, ApiError> {
    let given = [
        (BAR, asked.bar_timeframe.is_some()),
        (CANDLES, asked.candles.is_some()),
    ];
    let problems: Vec<Detail> = given
        .into_iter()
        .filter(|(_, given)| *given)
        .map(|(path, _)| detail(path, SECONDS_ONLY))
        .collect();
    match problems.is_empty() {
        true => Ok(Walked::Seconds),
        false => Err(refused(problems)),
    }
}

pub(crate) fn minutes_asked(asked: &AttachBody) -> Result<Walked, ApiError> {
    let mut problems = Vec::new();
    let bar = asked
        .bar_timeframe
        .as_deref()
        .and_then(BarTimeframe::from_name);
    if bar.is_none() {
        problems.push(detail(BAR, BARS));
    }
    let at = |member: &str| format!("{CANDLES}.{member}");
    let given = asked.candles.clone().unwrap_or_default();
    let candles = RunCandles::parse(&given).map_err(|refusals| {
        let each = refusals
            .iter()
            .map(|refusal| detail(&at(refusal.member), refusal.problem));
        problems.extend(each);
    });
    if let Ok(RunCandles {
        prefer: Some(_), ..
    }) = candles
    {
        problems.push(detail(&at(PREFER), NO_PREFER));
    }
    match (bar, candles) {
        (Some(bar), Ok(candles)) if problems.is_empty() => Ok(Walked::Minutes(bar, candles)),
        _ => Err(refused(problems)),
    }
}

fn run_refused(error: RunError) -> ApiError {
    match error {
        RunError::NotBacktestable(reasons) => day_not_backtestable(&reasons),
        RunError::Unsupported(words) => ApiError::unconfigured(words),
        RunError::OverBudget { bytes, budget, .. } => ApiError::too_large(format!(
            "the day needs {bytes} bytes, more than a replay's {budget}"
        )),
        other => ApiError::internal(other),
    }
}

pub(crate) async fn minute_attached(
    state: &AppState,
    attached: Attached,
    (walked, chain): (Walked, Option<ReadChain>),
    date: Date,
) -> Result<Attached, ApiError> {
    let Walked::Minutes(bar, candles) = walked else {
        return Ok(attached);
    };
    let root = candle_root(state)?;
    let dhan = state.app_data.as_ref().map(|data| data.join(KEPT_FOLDER));
    let read = tokio::task::spawn_blocking(move || {
        let ask = MinuteAsk {
            document: &attached.document,
            candles: candles.on(&root, dhan.as_deref()),
            bar: Some(bar),
            fill: (FillModel::NextBarOpen, None),
            sessions: &attached.sessions,
            risk_free_rates: &attached.risk_free_rates,
            date,
            ticks: &attached.ticks,
            holidays: &attached.holidays,
            splits: &attached.split_rows,
        };
        let minute = minute_day(&ask, chain, &AtomicBool::new(false));
        (attached, minute)
    });
    let (mut held, minute) = read.await.map_err(ApiError::internal)?;
    let minute = minute.map_err(run_refused)?;
    held.model = minute.model;
    held.minute_rows = minute.minute_rows;
    held.archived_dates = Arc::new(minute.archived_dates);
    held.labels.extend(minute.labels);
    held.warm = minute.daily.map(Warm::Daily);
    held.candle = Some(CandleStep {
        day: minute.day,
        bar,
        ticks: minute.ticks,
        events: minute.events,
    });
    Ok(held)
}
