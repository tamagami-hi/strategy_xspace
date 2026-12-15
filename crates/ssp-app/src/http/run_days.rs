use crate::http::error::ApiError;
use crate::http::results::Opened;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::results::json::read_json;
use ssp_core::results::view::{ViewDay, ViewTrade};
use std::collections::BTreeMap;
use time::Date;

pub(crate) const CALENDAR: &str = "calendar";
pub(crate) const SESSION: &str = "session";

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

pub(crate) fn basis(sessions: Option<&Sessions>) -> &'static str {
    match sessions {
        Some(_) => SESSION,
        None => CALENDAR,
    }
}
