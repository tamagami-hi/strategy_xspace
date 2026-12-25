use crate::db::{stock_splits, tables};
use crate::http::AppState;
use crate::http::candle_days::candle_root;
use crate::http::error::ApiError;
use serde_json::{Value, json};
use ssp_core::archive::chain::header::IST;
use ssp_core::feed::FeedError;
use ssp_core::feed::candle_bars::{FileFrame, session_end};
use ssp_core::feed::candle_files::CandleFiles;
use ssp_core::feed::candle_keys::Asked;
use ssp_core::feed::candle_pages::CandleRow;
use ssp_core::feed::candle_years::Years;
use ssp_core::instrument::{InstrumentKey, Kind};
use ssp_core::splits::StockSplit;
use ssp_core::tables::{Segment, SessionRow, session_in_force};
use std::collections::BTreeSet;
use time::macros::format_description;
use time::{Date, OffsetDateTime};

pub(crate) const CANDLES: &str = "candles";
const NO_CANDLE: &str = "no_candle";

fn bar_view(row: &CandleRow, frame: FileFrame) -> Value {
    let mut bar = json!({
        "ts": row.ts_open_ms,
        "open_paise": row.open,
        "high_paise": row.high,
        "low_paise": row.low,
        "close_paise": row.close,
        "volume": row.volume,
        "oi": row.oi,
        "partial": row.partial,
        "gapped": row.gapped,
    });
    if frame == FileFrame::Day {
        bar["built"] = json!(row.built);
    }
    bar
}

fn listed(dates: &BTreeSet<Date>) -> String {
    let dates: Vec<String> = dates.iter().map(Date::to_string).collect();
    dates.join(", ")
}

fn why_none(files: &CandleFiles, key: &InstrumentKey, date: Date) -> Result<String, FeedError> {
    let none = format!("the candle files hold no candle of {key} on {date}");
    if !key.kind().is_derivative() {
        return Ok(none);
    }
    let same = |held: &InstrumentKey| (held.kind(), held.venue()) == (key.kind(), key.venue());
    let day = files.listed_keys(key.name(), Asked::Day(date), &|_| false)?;
    let held: Vec<InstrumentKey> = day.into_iter().filter(same).collect();
    let expiries: BTreeSet<Date> = held.iter().filter_map(InstrumentKey::expiry).collect();
    if expiries.is_empty() {
        return Ok(none);
    }
    if !key.expiry().is_some_and(|asked| expiries.contains(&asked)) {
        let expiries = listed(&expiries);
        return Ok(format!(
            "{none}; that day they hold the expiry {expiries} alone"
        ));
    }
    let strikes = held.iter().map(InstrumentKey::strike_paise);
    Ok(match (strikes.clone().min(), strikes.max()) {
        (Some(low), Some(high)) if key.kind().is_option() => {
            format!("{none}; that day they hold strikes from {low} to {high} paise")
        }
        _ => none,
    })
}

fn why_unfinished(
    key: &InstrumentKey,
    date: Date,
    sessions: &[SessionRow],
    now: OffsetDateTime,
) -> Option<String> {
    let now = now.to_offset(IST);
    if date < now.date() {
        return None;
    }
    let unfinished = format!("{date} is not a finished day");
    if date > now.date() {
        return Some(unfinished);
    }
    let Some(row) = session_in_force(sessions, key.venue(), Segment::Fo, date) else {
        return Some(format!(
            "{unfinished}: no session is entered for it, so it is finished from midnight"
        ));
    };
    let close = row.close.format(format_description!("[hour]:[minute]"));
    (now.time() < row.close).then(|| {
        format!(
            "{unfinished}: its session closes at {} IST",
            close.unwrap_or_default()
        )
    })
}

async fn later_splits(
    state: &AppState,
    key: &InstrumentKey,
    date: Date,
) -> Result<Vec<String>, ApiError> {
    if key.kind() != Kind::Eq {
        return Ok(Vec::new());
    }
    let rows = stock_splits::rows(state.pool()?)
        .await
        .map_err(ApiError::internal)?;
    let later = rows
        .iter()
        .filter(|split| split.confirmed && split.symbol == key.name() && date < split.first_day);
    Ok(later.map(StockSplit::words).collect())
}

pub(crate) async fn answer(
    state: &AppState,
    key: InstrumentKey,
    date: Date,
    timeframe: &str,
) -> Result<Value, ApiError> {
    let frame = FileFrame::parse(timeframe).map_err(ApiError::from_feed)?;
    let files = CandleFiles {
        root: candle_root(state)?,
    };
    let sessions = tables::sessions(state.pool()?)
        .await
        .map_err(ApiError::internal)?;
    if let Some(why) = why_unfinished(&key, date, &sessions, state.clock.now()) {
        return Err(ApiError::from_feed(FeedError::NoData(why)));
    }
    let later = later_splits(state, &key, date).await?;
    let read = move || {
        let close = |key: &InstrumentKey| session_end(key, date, &sessions);
        let day = files.rows_to(&[key], date, frame, &close, &mut Years::default())?;
        let why = match day.rows.is_empty() {
            true => Some(why_none(&files, &key, date)?),
            false => None,
        };
        Ok::<_, FeedError>((day, why))
    };
    let (day, why) = tokio::task::spawn_blocking(read)
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::from_feed)?;
    let bars: Vec<Value> = day.rows.iter().map(|row| bar_view(row, frame)).collect();
    let mut answer = json!({
        "source": CANDLES,
        "bars": bars,
        "refused_frames": day.refused_frames,
        "day_files": day.day_files,
        "reason": why.map(|message| json!({ "code": NO_CANDLE, "message": message })),
    });
    if !later.is_empty() {
        answer["later_splits"] = json!(later);
    }
    Ok(answer)
}
