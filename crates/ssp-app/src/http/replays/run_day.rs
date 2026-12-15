use super::open::NewReplay;
use crate::auth::session::SignedIn;
use crate::db::runs::{self, RunRow};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::results::{opened, table};
use crate::replay::attach::AttachBody;
use crate::run_candles::{PATH, WITHDRAWN_PATH, stored_path_named};
use serde_json::{Value, json};
use ssp_core::backtest::record::BASE_VIEW;
use ssp_core::results::daily::{DAILY_FILE, DataSource};
use ssp_core::results::settings::SpecialSessions;
use ssp_core::results::view::ViewDay;
use time::Date;
use uuid::Uuid;

const CANDLES: &str = "candles";
const NEXT_BAR_OPEN: &str = "next_bar_open";
const PREFER: &str = "prefer";

pub(super) type RunDay = (NewReplay, Option<Value>);

async fn source_of(
    state: &AppState,
    signed: &SignedIn,
    run: Uuid,
    date: Date,
) -> Result<Option<DataSource>, ApiError> {
    let base = opened(state, signed, run, Some(BASE_VIEW)).await?;
    let days: Vec<ViewDay> = table(&base.view_file(DAILY_FILE))?;
    Ok(days
        .iter()
        .find(|viewed| viewed.day.date == date)
        .and_then(|viewed| viewed.day.data_source))
}

fn candles_of(run: &RunRow) -> Option<Value> {
    let mut candles = run.candles.as_ref()?.0.clone();
    if let Some(members) = candles.as_object_mut() {
        members.remove(PREFER);
        if members.get(PATH).and_then(Value::as_str) == Some(WITHDRAWN_PATH) {
            let read = stored_path_named(WITHDRAWN_PATH).map(|path| path.name());
            members.insert(PATH.to_string(), json!(read));
        }
    }
    Some(candles)
}

fn attached_as_run(run: &RunRow, on_candles: bool) -> Result<AttachBody, ApiError> {
    let special = SpecialSessions::from_name(&run.special_sessions)
        .ok_or_else(|| ApiError::internal("a run's special_sessions is not a known choice"))?;
    let (fill_model, fill_delay_seconds) = match on_candles {
        true => (NEXT_BAR_OPEN.to_string(), Some(0)),
        false => (
            run.fill_model.clone(),
            run.fill_delay_seconds.map(i64::from),
        ),
    };
    Ok(AttachBody {
        strategy_id: run.strategy_id,
        strategy_version: run.strategy_version,
        fill_model,
        fill_delay_seconds,
        capital_paise: run.capital_paise,
        brokerage_plan_id: run.brokerage_plan_id,
        include_untrusted_days: run.include_untrusted_days,
        special_sessions: special,
        bar_timeframe: on_candles.then(|| run.bar_timeframe.clone()).flatten(),
        candles: on_candles.then(|| candles_of(run)).flatten(),
    })
}

pub(super) async fn as_the_run_s_day(
    state: &AppState,
    signed: &SignedIn,
    body: NewReplay,
    date: Date,
) -> Result<RunDay, ApiError> {
    let Some(run) = body.run_id else {
        return Ok((body, None));
    };
    let Some(source) = source_of(state, signed, run, date).await? else {
        let said = json!({ "run_id": run, "held": false, "data_source": null });
        return Ok((body, Some(said)));
    };
    let row = runs::by_id(state.pool()?, run).await?;
    let row = row.ok_or_else(ApiError::not_found)?;
    let on_candles = source == DataSource::Candles;
    let strategy = attached_as_run(&row, on_candles)?;
    let said = json!({ "run_id": run, "held": true, "data_source": source.name() });
    let body = NewReplay {
        source: on_candles.then(|| CANDLES.to_string()),
        strategy: Some(strategy),
        ..body
    };
    Ok((body, Some(said)))
}
