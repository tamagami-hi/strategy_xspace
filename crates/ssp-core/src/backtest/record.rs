use super::days::Simulated;
use super::input::{LeftOut, RowsUsed};
use crate::calendar::session_dte::session_dte;
use crate::exchange::{Exchange, UnderlyingKind};
use crate::registry::key::Key;
use crate::registry::table::Registry;
use crate::results::events::Event;
use crate::results::fills::Fill;
use crate::results::settings::{SpecialSessions, iso_date, optional_date_map, optional_dates};
use crate::results::trades::Trade;
use crate::results::view::StrategyVersion;
use crate::spec::cross_events::CROSS_FIRED;
use crate::spec::stale::{DECISIONS_HELD_TO_CLOSE, DECISIONS_RESUMED};
use crate::tables::HolidayRow;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use time::Date;

pub const RUN_FILE: &str = "run.json";
pub const INSTRUMENTS_FILE: &str = "instruments.json";
pub const ANALYSIS_DIR: &str = "analysis";
pub const BASE_VIEW: &str = "base";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunRecord {
    pub strategy: StrategyVersion,
    pub document: serde_json::Value,
    pub underlying: String,
    pub exchange: String,
    #[serde(with = "iso_date")]
    pub date_from: Date,
    #[serde(with = "iso_date")]
    pub date_to: Date,
    pub data_mode: String,
    pub bar_timeframe: Option<String>,
    pub fill_model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill_delay_seconds: Option<u32>,
    pub capital_paise: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub benchmark_sharpe: Option<f64>,
    pub include_untrusted_days: bool,
    pub brokerage_plan: Option<String>,
    pub days_total: u32,
    pub days_traded: u32,
    pub left_out: Vec<LeftOut>,
    pub rows: RowsUsed,
    pub unknown_charges: BTreeSet<String>,
    #[serde(default, skip_serializing_if = "SpecialSessions::is_include")]
    pub special_sessions: SpecialSessions,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "optional_dates"
    )]
    pub special_days: Option<Vec<Date>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub candles: Option<CandlesRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chain_expiries: Option<BTreeMap<String, String>>,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "optional_date_map"
    )]
    pub session_dte: Option<BTreeMap<Date, Option<i16>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trade_session_dte: Option<BTreeMap<u32, Option<i16>>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub crosses_after_gaps: Option<Vec<GapDay>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub held_decisions: Option<Vec<HeldDay>>,
    pub ssp_core_version: String,
}

pub fn trade_session_dte(
    trades: &[Trade],
    exchange: Exchange,
    holidays: &[HolidayRow],
) -> BTreeMap<u32, Option<i16>> {
    let counted = |trade: &Trade| {
        let expiry = trade.expiry?;
        let sessions = session_dte(expiry, trade.entry_date, exchange, holidays).ok()?;
        i16::try_from(sessions).ok()
    };
    trades
        .iter()
        .map(|trade| (trade.trade_id, counted(trade)))
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GapDay {
    #[serde(with = "iso_date")]
    pub date: Date,
    pub longest_gap_seconds: u64,
}

pub fn crosses_after_gaps(events: &[Event]) -> Vec<GapDay> {
    let mut longest: BTreeMap<Date, u64> = BTreeMap::new();
    for event in events.iter().filter(|event| event.kind == CROSS_FIRED) {
        let Ok(detail) = serde_json::from_str::<serde_json::Value>(&event.detail) else {
            continue;
        };
        let across = detail["across_unknown"].as_bool() == Some(true);
        let Some(gap) = detail["gap_seconds"].as_u64().filter(|_| across) else {
            continue;
        };
        let day = longest.entry(event.date).or_default();
        *day = (*day).max(gap);
    }
    let mut days: Vec<GapDay> = longest
        .into_iter()
        .map(|(date, longest_gap_seconds)| GapDay {
            date,
            longest_gap_seconds,
        })
        .collect();
    days.sort_by_key(|day| std::cmp::Reverse(day.longest_gap_seconds));
    days
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldDay {
    #[serde(with = "iso_date")]
    pub date: Date,
    pub held: u64,
}

pub fn held_decisions(events: &[Event]) -> Vec<HeldDay> {
    let mut held: BTreeMap<Date, u64> = BTreeMap::new();
    let ended = [DECISIONS_RESUMED, DECISIONS_HELD_TO_CLOSE];
    for event in events
        .iter()
        .filter(|event| ended.contains(&event.kind.as_str()))
    {
        let detail = serde_json::from_str::<serde_json::Value>(&event.detail);
        let count = detail.ok().and_then(|detail| detail["held"].as_u64());
        *held.entry(event.date).or_default() += count.unwrap_or_default();
    }
    held.into_iter()
        .map(|(date, held)| HeldDay { date, held })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandlesRecord {
    pub path: String,
    pub slippage_paise: u32,
    pub iv: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstrumentRecord {
    pub id: u32,
    pub key: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Instruments {
    pub instruments: Vec<InstrumentRecord>,
}

impl RunRecord {
    pub fn underlying_kind(&self) -> Option<UnderlyingKind> {
        match self.document.get("underlying")?.get("type")?.as_str()? {
            "index" => Some(UnderlyingKind::Index),
            "stock" => Some(UnderlyingKind::Stock),
            _ => None,
        }
    }
}

impl Instruments {
    pub fn read(folder: &Path) -> Result<Option<Self>, String> {
        let path = folder.join(INSTRUMENTS_FILE);
        if !path.exists() {
            return Ok(None);
        }
        let text = std::fs::read(&path).map_err(|error| error.to_string())?;
        serde_json::from_slice(&text).map_err(|error| error.to_string())
    }

    pub fn charged_elsewhere(&self, run: Exchange) -> BTreeMap<u32, Exchange> {
        let keys = self.instruments.iter();
        elsewhere(
            keys.filter_map(|item| Some((item.id, Key::parse(&item.key)?))),
            run,
        )
    }
}

pub fn fills_elsewhere(
    fills: &[Fill],
    registry: &Registry,
    run: Exchange,
) -> BTreeMap<u32, Exchange> {
    let keys = fills.iter().map(|fill| fill.security_id);
    elsewhere(
        keys.filter_map(|id| Some((id, registry.key(id)?.clone()))),
        run,
    )
}

fn elsewhere(keys: impl Iterator<Item = (u32, Key)>, run: Exchange) -> BTreeMap<u32, Exchange> {
    keys.filter_map(|(id, key)| match key {
        Key::StockFuture { exchange, .. } if exchange != run => Some((id, exchange)),
        _ => None,
    })
    .collect()
}

pub(super) fn instruments(simulated: &Simulated, registry: &Registry) -> Instruments {
    let carried: BTreeSet<u32> = simulated
        .fills
        .iter()
        .map(|fill| fill.security_id)
        .chain(
            simulated
                .events
                .iter()
                .filter_map(|event| event.security_id),
        )
        .collect();
    Instruments {
        instruments: carried
            .into_iter()
            .filter_map(|id| {
                let key = registry.key(id)?;
                Some(InstrumentRecord {
                    id,
                    key: key.spelling(),
                })
            })
            .collect(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/cross_gaps.rs"]
mod cross_gaps_tests;
