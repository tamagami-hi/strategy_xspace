use super::NO_DAY_MEASURED;
use crate::auth::session::SignedIn;
use crate::db::market_events::{self, NamedDay};
use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Params;
use crate::http::minutes::second_dates;
use crate::replay::whatif::installed::{Desk, Installed, Rows};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use ssp_core::exchange::UnderlyingKind;
use ssp_core::results::ResultsError;
use ssp_core::tables::{InstrumentKind, LotSizeRow};
use ssp_core::whatif::band_file::band_file;
use ssp_core::whatif::form::{Form, Kind, Shape};
use ssp_core::whatif::ground::Ground;
use ssp_core::whatif::judge::FIRST_START;
use ssp_core::whatif::paths_report::clock;
use ssp_core::whatif::seen::ENDS;
use ssp_core::whatif::straddle_band::{BandDay, LAST_DAYS, after_each_day};
use ssp_core::whatif::watch::WATCHED_FROM;
use ssp_core::whatif::watch_file::{Counted, Record, read_watched, record, watch_file};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::macros::{format_description, time};
use time::{Date, Duration, Time};

const NOT_JUDGED: &str = "not_judged_yet";
const CASH_OPENS: Time = time!(9:15);
const LAST_START: &str = "15:29";
const NOT_OPENED: &str = "not_opened_yet";
const UNREAD: &str = "unread";
const NO_RULE: &str = "no_rule";

#[derive(Debug, Deserialize)]
pub struct OfferAsked {
    pub underlying: String,
}

fn first_start() -> Result<String, ApiError> {
    let first = CASH_OPENS + Duration::seconds(FIRST_START as i64);
    let words = first.format(format_description!("[hour]:[minute]"));
    words.map_err(ApiError::internal)
}

type Refused = BTreeMap<Date, &'static str>;

fn words(form: Form) -> String {
    let shape = match form.shape {
        Shape::Blend => {
            "volatility stays partly with the index's place and partly with each strike"
        }
        Shape::Height => "the whole smile moves up or down with the index",
        Shape::Slope => "volatility moves along the smile's own slope",
    };
    let kind = match form.kind {
        Kind::One => "by one number a side",
        Kind::CalmAndNervous => "by one number for a calm start and one for a nervous one",
        Kind::GrowsWithTheMove => "by a number that grows with the size of the move",
    };
    format!("{shape}, {kind}")
}

fn rule_view(installed: &Installed) -> Value {
    let rule = &installed.rule;
    json!({
        "version": rule.version,
        "form": rule.form.name(),
        "form_words": words(rule.form),
        "made_on": rule.made_on,
        "years": rule.years.iter().map(|held| held.year).collect::<Vec<i32>>(),
        "bends": rule.bends_sha256.is_some(),
    })
}

fn spreads_view(installed: &Installed) -> Option<Value> {
    let [falls, rises] = installed.spreads.as_ref()?.fast_days;
    Some(json!({"days": {"fast_fall": falls, "fast_rise": rises}}))
}

fn listed(days: impl IntoIterator<Item = Date>) -> Vec<String> {
    days.into_iter().map(|day| day.to_string()).collect()
}

fn named_view(day: &NamedDay, refused: &Refused) -> Value {
    let mut named = json!({"day": day.date.to_string(), "words": day.description});
    if let Some(reason) = refused.get(&day.date) {
        named["reason"] = json!(reason);
    }
    named
}

fn nothing_judged() -> Value {
    json!({
        "paths": null,
        "prices": null,
        "after_a_turn": null,
        "after_a_fast_move": null,
        "time_alone": [],
    })
}

#[derive(Debug, Default)]
struct Days {
    expiries: Vec<Date>,
    minutes: Vec<Date>,
    seconds: Vec<Date>,
    refused: Refused,
    watch: Value,
}

fn counted(ends: &[Counted; ENDS.len()]) -> Value {
    let each = ENDS.iter().zip(ends).map(|((name, _), counted)| {
        let found = json!({
            "days": counted.days,
            "within_90": counted.within_90,
            "within_50": counted.within_50,
            "below": counted.below,
            "above": counted.above,
        });
        (name.to_string(), found)
    });
    Value::Object(each.collect())
}

fn band_view(of: Option<(&Path, &Installed)>) -> Value {
    let read = of.map(|(data, installed)| {
        let file = band_file(data, installed.ground.index());
        let rows: Vec<BandDay> = read_watched(&file).map_err(|error| (file, error))?;
        Ok::<_, (PathBuf, ResultsError)>(after_each_day(&rows, &installed.version()))
    });
    let (days, reason) = match read.transpose() {
        Ok(days) => (days.unwrap_or_default(), None),
        Err((file, error)) => {
            tracing::warn!("what if: {}: {error}", file.display());
            (Vec::new(), Some(UNREAD))
        }
    };
    let days = days.iter().map(|(day, last)| {
        json!({
            "day": day.to_string(),
            "counted": last.counted,
            "inside": last.inside,
            "warns": last.warns(),
        })
    });
    let mut band = json!({
        "last_days": LAST_DAYS,
        "after_each_day": days.collect::<Vec<Value>>(),
    });
    if let Some(reason) = reason {
        band["reason"] = json!(reason);
    }
    band
}

fn watch_view(data: Option<&Path>, installed: Option<&Installed>) -> Value {
    let read = data.zip(installed).map(|(data, installed)| {
        let file = watch_file(data, installed.ground.index());
        let rows = read_watched(&file).map_err(|error| (file, error))?;
        Ok::<_, (PathBuf, ResultsError)>(record(&rows, &installed.version()))
    });
    let (found, reason) = match read {
        Some(Ok(found)) if found.days > 0 => (found, None),
        Some(Err((file, error))) => {
            tracing::warn!("what if: {}: {error}", file.display());
            (Record::default(), Some(UNREAD))
        }
        _ => (Record::default(), Some(NOT_OPENED)),
    };
    let starts = found.starts.iter();
    let starts = starts.map(|(start, ends)| (clock(usize::from(*start)), counted(ends)));
    let mut watch = json!({
        "since": found.since.unwrap_or(WATCHED_FROM).to_string(),
        "days": found.days,
        "closed_outside": found.closed_outside,
        "starts": starts.collect::<Map<String, Value>>(),
        "straddle_band": band_view(data.zip(installed)),
    });
    if let Some(reason) = reason {
        watch["reason"] = json!(reason);
    }
    watch
}

fn days_of(installed: &Installed, ground: &Ground, by_the_second: BTreeSet<Date>) -> Days {
    let by_the_minute: BTreeSet<Date> = ground.chain_days().iter().copied().collect();
    let refused = by_the_minute.union(&by_the_second);
    let refused = refused.filter_map(|day| Some((*day, installed.refuses(ground, *day)?)));
    let refused: Refused = refused.collect();
    let open = |days: BTreeSet<Date>| {
        let days = days.into_iter();
        days.filter(|day| !refused.contains_key(day)).collect()
    };
    Days {
        expiries: Vec::new(),
        minutes: open(by_the_minute),
        seconds: open(by_the_second),
        refused,
        watch: Value::Null,
    }
}

fn lot_view(rows: &[LotSizeRow], underlying: &str) -> Vec<Value> {
    let mut held: Vec<&LotSizeRow> = rows
        .iter()
        .filter(|row| row.underlying == underlying)
        .filter(|row| row.instrument_kind == InstrumentKind::IndexOption)
        .collect();
    held.sort_by_key(|row| row.first_expiry);
    held.iter()
        .map(|row| json!({"from": row.first_expiry.to_string(), "units": row.lot_size}))
        .collect()
}

async fn desk_for(state: &AppState, underlying: &str) -> Result<Arc<Desk>, &'static str> {
    let desk = state.what_if.desk().await.map_err(|why| why.name())?;
    let is_its = desk.installed.ground.index().name() == underlying;
    is_its.then_some(desk).ok_or(NO_RULE)
}

pub async fn offer(
    State(state): State<AppState>,
    _signed: SignedIn,
    Params(asked): Params<OfferAsked>,
) -> Result<Json<Value>, ApiError> {
    let underlying = asked.underlying;
    let desk = desk_for(&state, &underlying).await;
    let pool = state.pool()?;
    let named = market_events::named_days(pool, &underlying).await?;
    let lots = tables::lot_sizes(pool).await.map_err(ApiError::internal)?;
    let archive = state
        .sources
        .as_ref()
        .map(|sources| sources.archive.clone());
    let (of, kept) = (underlying.clone(), Arc::clone(&state.chain_expiries));
    let days = match &desk {
        Err(_) => Days {
            watch: watch_view(None, None),
            ..Days::default()
        },
        Ok(desk) => {
            let installed = Arc::clone(&desk.installed);
            let data = state.app_data.clone();
            let rows = Rows::read(pool).await;
            let rows = rows.map_err(ApiError::internal)?;
            let read = tokio::task::spawn_blocking(move || {
                let seconds = second_dates(archive.as_deref(), &of);
                let ground = installed.as_it_stands(&rows)?;
                let days = days_of(&installed, &ground, seconds);
                let root = installed.candles.as_path();
                let expiries = kept.of(root, UnderlyingKind::Index, &of, &days.minutes);
                let expiries = expiries.into_iter().filter(|(day, expiry)| day == expiry);
                Ok::<_, String>(Days {
                    expiries: expiries.map(|(day, _)| day).collect(),
                    watch: watch_view(data.as_deref(), Some(&installed)),
                    ..days
                })
            });
            let read = read.await.map_err(ApiError::internal)?;
            read.map_err(ApiError::internal)?
        }
    };
    let held: BTreeSet<Date> = days.minutes.iter().chain(&days.seconds).copied().collect();
    let offered = |day: &NamedDay| held.contains(&day.date) || days.refused.contains_key(&day.date);
    let offered: Vec<Value> = named
        .iter()
        .filter(|day| offered(day))
        .map(|day| named_view(day, &days.refused))
        .collect();
    let with_events: BTreeSet<i32> = named.iter().map(|day| day.date.year()).collect();
    let entered = held.iter().map(|day| day.year());
    let entered = entered.map(|year| (year.to_string(), json!(with_events.contains(&year))));
    let refused = days.refused.iter();
    let refused = refused.map(|(day, reason)| json!({"day": day.to_string(), "reason": reason}));
    let (desk, why) = (desk.as_ref().ok(), desk.as_ref().err());
    let spreads = desk.and_then(|desk| spreads_view(&desk.installed));
    let mut missing = json!({"vix_groups": NOT_JUDGED});
    if spreads.is_none() {
        missing["spreads"] = json!(NO_DAY_MEASURED);
    }
    if let Some(why) = why {
        missing["rule"] = json!(why);
    }
    Ok(Json(json!({
        "underlying": underlying,
        "rule": desk.map(|desk| rule_view(&desk.installed)),
        "expiry_days": listed(days.expiries),
        "first_day": held.first().map(Date::to_string),
        "refused": refused.collect::<Vec<Value>>(),
        "days": {"minutes": listed(days.minutes), "seconds": listed(days.seconds)},
        "starts": {"first": first_start()?, "every_minutes": 1, "last": LAST_START},
        "vix_groups": [],
        "marks": nothing_judged(),
        "named_days": offered,
        "events_entered": entered.collect::<Map<String, Value>>(),
        "watch": days.watch,
        "spreads": spreads,
        "notes": desk.map_or(&[][..], |desk| &desk.installed.notes),
        "shares": desk.is_some_and(|desk| desk.installed.shares.is_some()),
        "lot_sizes": lot_view(&lots, &underlying),
        "missing": missing,
    })))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/http/what_if_offer.rs"]
mod tests;
