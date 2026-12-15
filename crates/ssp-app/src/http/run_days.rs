use crate::http::error::ApiError;
use crate::http::results::Opened;
use serde::Serialize;
use ssp_core::backtest::record::{ANALYSIS_DIR, RUN_FILE, RunRecord};
use ssp_core::results::json::{read_json, write_json};
use ssp_core::results::view::{VIEW_DIR, ViewDay, ViewTrade};
use std::collections::BTreeMap;
use std::path::Path;
use time::Date;

pub(crate) const CALENDAR: &str = "calendar";
pub(crate) const SESSION: &str = "session";
pub(crate) const SESSION_DTE_FILE: &str = "session_dte.json";

#[derive(Serialize)]
struct SessionDte<'s> {
    days: BTreeMap<String, Option<i16>>,
    trades: &'s BTreeMap<u32, Option<i16>>,
}

pub(crate) fn record_of(opened: &Opened) -> Result<Option<RunRecord>, ApiError> {
    let path = opened.folder.join(RUN_FILE);
    if !path.exists() {
        return Ok(None);
    }
    read_json(&path).map(Some).map_err(ApiError::internal)
}

pub(crate) struct Sessions {
    days: BTreeMap<Date, Option<i16>>,
    trades: BTreeMap<u32, Option<i16>>,
}

impl Sessions {
    pub(crate) fn of(record: Option<&RunRecord>) -> Option<Self> {
        let record = record?;
        let days = record.session_dte.clone()?;
        let trades = record.trade_session_dte.clone().unwrap_or_default();
        Some(Self { days, trades })
    }

    pub(crate) fn read(opened: &Opened) -> Result<Option<Self>, ApiError> {
        Ok(Self::of(record_of(opened)?.as_ref()))
    }

    pub(crate) fn on_days(&self, days: &mut [ViewDay]) {
        for viewed in days {
            let date = viewed.day.date;
            viewed.day.dte_nearest = self.days.get(&date).copied().flatten();
        }
    }

    pub(crate) fn on_trades(&self, trades: &mut [ViewTrade]) {
        for viewed in trades {
            let id = viewed.trade.trade_id;
            viewed.trade.dte = self.trades.get(&id).copied().flatten();
        }
    }
}

pub(crate) fn write_session_dte(folder: &Path, sessions: &Sessions) -> Result<(), String> {
    let kept = folder.join(SESSION_DTE_FILE);
    let partial = folder.join(format!(".{SESSION_DTE_FILE}.partial"));
    let days = sessions.days.iter();
    let file = SessionDte {
        days: days.map(|(date, dte)| (date.to_string(), *dte)).collect(),
        trades: &sessions.trades,
    };
    write_json(&partial, &file).map_err(|error| error.to_string())?;
    std::fs::rename(&partial, &kept).map_err(|error| error.to_string())
}

pub(crate) fn keep_session_dte(run: &Path, view: &str) {
    let folder = run.join(ANALYSIS_DIR).join(view).join(VIEW_DIR);
    let record = run.join(RUN_FILE);
    if folder.join(SESSION_DTE_FILE).exists() || !folder.exists() || !record.exists() {
        return;
    }
    let sessions = read_json::<RunRecord>(&record)
        .map_err(|error| error.to_string())
        .map(|record| Sessions::of(Some(&record)));
    let written = match sessions {
        Ok(None) => Ok(()),
        Ok(Some(sessions)) => write_session_dte(&folder, &sessions),
        Err(error) => Err(error),
    };
    if let Err(error) = written {
        tracing::warn!("analysis: the view {view} reads calendar DTE: {error}");
    }
}

pub(crate) fn basis(sessions: Option<&Sessions>) -> &'static str {
    match sessions {
        Some(_) => SESSION,
        None => CALENDAR,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/run_days.rs"]
mod tests;
