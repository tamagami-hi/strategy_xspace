use crate::envelope::{Keys, Meta, Params, RequestId};
use crate::format::{Cell, ColumnKind, Format, Table, TableRow};
use crate::held::Reading;
use crate::http::{FeedState, blocking};
use crate::routes::{resolved, respond, untrusted_allowed};
use crate::routes_indices::file_address;
use axum::Extension;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use serde::Deserialize;
use ssp_core::archive::chain::header::ist_date;
use ssp_core::feed::FeedError;
use ssp_core::feed::address::Origin;
use ssp_core::feed::candle_bars::FileFrame;
use ssp_core::feed::candle_pages::{CandlePage, CandleRow, Cut, PageAsk, walk};
use ssp_core::feed::candle_years::Years;
use ssp_core::feed::candles::{CandleFrame, CandleQuery};
use ssp_core::feed::page::Position;
use ssp_core::feed::time::parse_instant;
use ssp_core::instrument::InstrumentKey;
use std::mem::size_of;
use time::Date;

const DERIVED_SECURITIES: usize = 20;
const FILE_SECURITIES: usize = 100;
const DAY: &str = "1d";
const GREEKS: [&str; 5] = ["iv", "delta", "gamma", "theta", "vega"];

#[derive(Debug, Deserialize)]
pub struct CandlesParams {
    timeframe: String,
    from: String,
    to: String,
    source: Option<String>,
    origin: Option<String>,
    format: Option<String>,
    allow_untrusted: Option<String>,
    cursor: Option<String>,
    greeks: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Source {
    Files,
    Derived,
}

impl Source {
    fn of(text: Option<&str>) -> Result<Self, FeedError> {
        match text {
            None | Some("candles") => Ok(Self::Files),
            Some("derived") => Ok(Self::Derived),
            Some(other) => Err(FeedError::BadRequest(format!(
                "{other} is neither candles nor derived"
            ))),
        }
    }
}

struct Shape {
    files: bool,
    greeks: bool,
    day: bool,
}

fn columns(shape: &Shape) -> Vec<(String, ColumnKind)> {
    let mut columns = vec![
        ("ts_close", ColumnKind::Unsigned),
        ("open_paise", ColumnKind::Signed),
        ("high_paise", ColumnKind::Signed),
        ("low_paise", ColumnKind::Signed),
        ("close_paise", ColumnKind::Signed),
        ("volume", ColumnKind::Unsigned),
    ];
    if shape.files {
        columns.push(("oi", ColumnKind::Unsigned));
    }
    columns.extend([
        ("gapped", ColumnKind::Unsigned),
        ("partial", ColumnKind::Unsigned),
    ]);
    if shape.files && shape.day {
        columns.push(("built", ColumnKind::Unsigned));
    }
    if shape.greeks {
        columns.extend(GREEKS.map(|name| (name, ColumnKind::Float)));
    }
    columns
        .into_iter()
        .map(|(name, kind)| (name.to_string(), kind))
        .collect()
}

fn cells(row: &CandleRow, shape: &Shape) -> Vec<Cell> {
    let flag = |held: Option<bool>| held.map_or(Cell::Absent, |on| Cell::Unsigned(u64::from(on)));
    let mut cells = vec![
        Cell::Unsigned(row.ts_close_ms),
        Cell::Signed(row.open),
        Cell::Signed(row.high),
        Cell::Signed(row.low),
        Cell::Signed(row.close),
        row.volume.map_or(Cell::Absent, Cell::Unsigned),
    ];
    if shape.files {
        cells.push(row.oi.map_or(Cell::Absent, Cell::Unsigned));
    }
    cells.extend([
        row.gapped
            .map_or(Cell::Absent, |gapped| Cell::Unsigned(u64::from(gapped))),
        flag(row.partial),
    ]);
    if shape.files && shape.day {
        cells.push(flag(row.built));
    }
    if shape.greeks {
        cells.extend(
            row.greeks
                .map(|greek| greek.map_or(Cell::Absent, Cell::Float)),
        );
    }
    cells
}

fn table_of(page: &CandlePage, keys: &[String], shape: &Shape) -> Table {
    let rows = page
        .rows
        .iter()
        .map(|row| TableRow {
            ts_ms: row.ts_open_ms,
            key: keys[row.instrument].clone(),
            cells: cells(row, shape),
        })
        .collect();
    Table {
        time_column: "ts_open",
        columns: columns(shape),
        rows,
    }
}

fn dates_between(from_ms: u64, to_ms: u64) -> Result<Vec<Date>, FeedError> {
    let date = |ms| ist_date(ms).ok_or_else(|| FeedError::BadTime(format!("{ms} is out of range")));
    if from_ms >= to_ms {
        return Err(FeedError::BadTime("from is not before to".to_string()));
    }
    let (mut at, last) = (date(from_ms)?, date(to_ms)?);
    let mut dates = vec![at];
    while at < last {
        at = at.next_day().unwrap_or(last);
        dates.push(at);
    }
    Ok(dates)
}

fn file_keys(state: &FeedState, given: &[String]) -> Result<Vec<InstrumentKey>, FeedError> {
    if given.is_empty() {
        return Err(FeedError::BadRequest("key is required".to_string()));
    }
    if given.len() > FILE_SECURITIES {
        return Err(FeedError::SpanTooLarge(format!(
            "at most {FILE_SECURITIES} securities per request"
        )));
    }
    given.iter().map(|text| file_address(state, text)).collect()
}

pub async fn candles(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Extension(reading): Extension<Reading>,
    headers: HeaderMap,
    Keys(given): Keys,
    Params(query): Params<CandlesParams>,
) -> Response {
    let answered = async {
        let source = Source::of(query.source.as_deref())?;
        let format = Format::of(query.format.as_deref(), &headers)?;
        let greeks = query.greeks.as_deref() == Some("1");
        let frame = CandleFrame::parse(&query.timeframe)?;
        let ask = PageAsk {
            from_ms: parse_instant(&query.from)?,
            to_ms: parse_instant(&query.to)?,
            after: query.cursor.as_deref().map(Position::parse).transpose()?,
            rows: format.row_limit(),
            bytes: state.limits.page_bytes(),
        };
        let shape = Shape {
            files: source == Source::Files,
            greeks,
            day: query.timeframe == DAY,
        };
        let (mut meta, page, keys) = match source {
            Source::Derived => {
                if greeks {
                    return Err(FeedError::BadRequest(
                        "greeks come from the candle files alone".to_string(),
                    ));
                }
                let instruments = resolved(&given, query.origin.as_deref(), DERIVED_SECURITIES)?;
                let asked = CandleQuery {
                    frame,
                    from_ms: ask.from_ms,
                    to_ms: ask.to_ms,
                    allow_untrusted: untrusted_allowed(query.allow_untrusted.as_deref()),
                };
                let (feed, tables) = (state.feed()?, state.tables());
                let keys: Vec<String> =
                    instruments.iter().map(|(key, _)| key.to_string()).collect();
                let sizes = sizes_of(&keys, &shape);
                let held = instruments.clone();
                let page = blocking(move || {
                    let plan = feed.derived_plan(&held, asked)?;
                    let bytes = |row: &CandleRow| sizes[row.instrument];
                    walk(&plan.dates(), ask, &bytes, &|| reading.is_over(), |date| {
                        feed.derived_day(&held, &plan, date, asked, &tables.sessions)
                    })
                })
                .await?;
                let mut meta = Meta::new("derived", &id);
                let first = instruments.first().map(|(_, origin)| *origin);
                meta.origin = first
                    .filter(|first| instruments.iter().all(|(_, origin)| origin == first))
                    .map(Origin::name);
                meta.axis_untrusted = page.axis_untrusted;
                (meta, page, keys)
            }
            Source::Files => {
                if query.origin.is_some() {
                    return Err(FeedError::BadRequest(
                        "origin chooses among archived seconds".to_string(),
                    ));
                }
                let instruments = file_keys(&state, &given)?;
                let files = state
                    .candles
                    .clone()
                    .ok_or_else(|| FeedError::Unconfigured("no candle data".to_string()))?;
                let frame = FileFrame::parse(&query.timeframe)?;
                let sessions = state.tables();
                let dates = dates_between(ask.from_ms, ask.to_ms)?;
                let keys: Vec<String> = instruments.iter().map(ToString::to_string).collect();
                let sizes = sizes_of(&keys, &shape);
                let page = blocking(move || {
                    let bytes = |row: &CandleRow| sizes[row.instrument];
                    let mut years = Years::default();
                    walk(&dates, ask, &bytes, &|| reading.is_over(), |date| {
                        files.rows(&instruments, date, frame, &sessions.sessions, &mut years)
                    })
                })
                .await?;
                let mut meta = Meta::new("candles", &id);
                meta.refused_frames = Some(page.refused_frames);
                meta.day_files =
                    (frame == FileFrame::Day).then(|| page.day_files.iter().cloned().collect());
                (meta, page, keys)
            }
        };
        meta.as_of_ts = Some(ask.to_ms);
        meta.truncated_at = page.cut.map(Cut::name);
        meta.next_cursor = page.next.map(Position::cursor);
        table_of(&page, &keys, &shape).response(format, &meta)
    };
    respond(&id, answered.await)
}

fn sizes_of(keys: &[String], shape: &Shape) -> Vec<usize> {
    let cells = columns(shape).len() * size_of::<Cell>();
    let row = size_of::<CandleRow>() + size_of::<TableRow>() + cells;
    keys.iter().map(|key| row + key.len()).collect()
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/routes_candles.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/feed/candle_weight.rs"]
mod weight;
