use crate::envelope::{Failure, Meta, RequestId, answer};
use crate::format::{Cell, ColumnKind, Format, Table, TableRow};
use crate::http::{FeedState, blocking, date_of};
use crate::refresh::catalogue;
use axum::Extension;
use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use ssp_core::archive::chain::columns::Column;
use ssp_core::archive::layout::Underlying;
use ssp_core::catalogue::build::Query as CatalogueQuery;
use ssp_core::feed::FeedError;
use ssp_core::feed::address::{Instrument, Origin};
use ssp_core::feed::candles::{CandleFrame, CandleQuery, Candles};
use ssp_core::feed::chain::{Cell as ChainCell, ChainAnswer, ChainQuery, Strikes};
use ssp_core::feed::field::Field;
use ssp_core::feed::instruments::{InstrumentQuery, InstrumentRow, KindFilter};
use ssp_core::feed::series::{Asked, Level, Range, Read, Value as FeedValue};
use ssp_core::feed::time::parse_instant;

const SECONDS_SECURITIES: usize = 50;
const CANDLE_SECURITIES: usize = 20;
const SNAPSHOT_SECURITIES: usize = 200;
const LIST_LIMIT: usize = 1_000;

fn respond(id: &RequestId, answered: Result<Response, FeedError>) -> Response {
    answered.unwrap_or_else(|error| Failure::of(&error, id).into_response())
}

fn untrusted_allowed(text: Option<&str>) -> bool {
    text == Some("1")
}

fn addresses(security_id: Option<&str>, key: Option<&str>) -> Vec<String> {
    [security_id, key]
        .into_iter()
        .flatten()
        .flat_map(|list| list.split(','))
        .filter(|one| !one.is_empty())
        .map(str::to_string)
        .collect()
}

fn resolved(
    state: &FeedState,
    given: &[String],
    origin: Option<&str>,
    most: usize,
) -> Result<Vec<(Instrument, Origin)>, FeedError> {
    if given.is_empty() {
        return Err(FeedError::BadRequest(
            "security_id or key is required".to_string(),
        ));
    }
    if given.len() > most {
        return Err(FeedError::SpanTooLarge(format!(
            "at most {most} securities per request"
        )));
    }
    let asked = origin.map(Origin::parse).transpose()?;
    let feed = state.feed()?;
    given
        .iter()
        .map(|address| {
            let instrument = Instrument::resolve(&feed.registry, address)?;
            let origin = Origin::of(&instrument.key, asked)?;
            Ok((instrument, origin))
        })
        .collect()
}

fn asked_of(
    instruments: Vec<(Instrument, Origin)>,
    fields: Option<&str>,
) -> Result<(Vec<Asked>, Vec<String>), FeedError> {
    let names: Vec<String> = fields
        .ok_or_else(|| FeedError::BadRequest("fields is required".to_string()))?
        .split(',')
        .map(str::to_string)
        .collect();
    let asked = instruments
        .into_iter()
        .map(|(instrument, origin)| {
            let fields = names
                .iter()
                .map(|name| Field::parse(name, &instrument.key, origin))
                .collect::<Result<_, _>>()?;
            Ok(Asked {
                instrument,
                origin,
                fields,
            })
        })
        .collect::<Result<_, FeedError>>()?;
    Ok((asked, names))
}

fn kind_of(field: Field) -> ColumnKind {
    match field {
        Field::Column(Column::Quantity(_)) => ColumnKind::Unsigned,
        Field::Depth => ColumnKind::Text,
        Field::Column(Column::Price(_)) | Field::SpotPrice | Field::Vix => ColumnKind::Signed,
    }
}

fn depth_level(level: &Level) -> Value {
    let mut object = Map::new();
    let mut put = |name: &str, value: Option<Value>| {
        if let Some(value) = value {
            object.insert(name.to_string(), value);
        }
    };
    put("bid_price", level.bid_price.map(Value::from));
    put("bid_qty", level.bid_qty.map(Value::from));
    put("bid_orders", level.bid_orders.map(Value::from));
    put("ask_price", level.ask_price.map(Value::from));
    put("ask_qty", level.ask_qty.map(Value::from));
    put("ask_orders", level.ask_orders.map(Value::from));
    Value::Object(object)
}

fn cell_of(value: Option<&FeedValue>) -> Cell {
    match value {
        None => Cell::Absent,
        Some(FeedValue::Price(price)) => Cell::Signed(*price),
        Some(FeedValue::Quantity(quantity)) => Cell::Unsigned(*quantity),
        Some(FeedValue::Depth(levels)) => {
            let levels: Vec<Value> = levels.iter().map(depth_level).collect();
            Cell::Text(Value::Array(levels).to_string())
        }
    }
}

fn page<T>(
    rows: Vec<T>,
    cursor: Option<&str>,
    limit: usize,
) -> Result<(Vec<T>, Option<String>), FeedError> {
    let start: usize = match cursor {
        Some(text) => text
            .parse()
            .map_err(|_| FeedError::BadRequest(format!("{text} is not a cursor")))?,
        None => 0,
    };
    let end = start.saturating_add(limit).min(rows.len());
    let next = (end < rows.len()).then(|| end.to_string());
    Ok((
        rows.into_iter()
            .skip(start)
            .take(end.saturating_sub(start))
            .collect(),
        next,
    ))
}

fn read_table(read: Read, asked: &[Asked], names: &[String]) -> Table {
    let columns = names
        .iter()
        .zip(&asked[0].fields)
        .map(|(name, field)| (name.clone(), kind_of(*field)))
        .collect();
    let rows = read
        .rows
        .iter()
        .map(|row| {
            let instrument = &asked[row.instrument].instrument;
            TableRow {
                ts_ms: row.timestamp_ms,
                security_id: instrument.security_id,
                key: instrument.key.spelling(),
                cells: row
                    .values
                    .iter()
                    .map(|value| cell_of(value.as_ref()))
                    .collect(),
            }
        })
        .collect();
    Table {
        time_column: "ts",
        columns,
        rows,
    }
}

#[derive(Debug, Deserialize)]
pub struct SecondsQuery {
    security_id: Option<String>,
    key: Option<String>,
    fields: Option<String>,
    from: String,
    to: String,
    origin: Option<String>,
    format: Option<String>,
    allow_untrusted: Option<String>,
    cursor: Option<String>,
}

fn origin_name(asked: &[Asked]) -> Option<String> {
    let first = asked.first()?.origin;
    asked
        .iter()
        .all(|one| one.origin == first)
        .then(|| first.name())
}

pub async fn seconds(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Query(query): Query<SecondsQuery>,
) -> Response {
    let answered = async {
        let format = Format::of(query.format.as_deref(), &headers)?;
        let given = addresses(query.security_id.as_deref(), query.key.as_deref());
        let instruments = resolved(&state, &given, query.origin.as_deref(), SECONDS_SECURITIES)?;
        let (asked, names) = asked_of(instruments, query.fields.as_deref())?;
        let range = Range {
            from_ms: parse_instant(&query.from)?,
            to_ms: parse_instant(&query.to)?,
            allow_untrusted: untrusted_allowed(query.allow_untrusted.as_deref()),
        };
        let feed = state.feed()?;
        let (read, asked) = blocking(move || Ok((feed.read(&asked, range)?, asked))).await?;
        let mut meta = Meta::new(if read.stored { "store" } else { "archive" }, &id);
        meta.origin = origin_name(&asked);
        meta.axis_untrusted = read.axis_untrusted;
        meta.as_of_ts = Some(range.to_ms);
        let gaps: Vec<Value> = read
            .gaps
            .iter()
            .map(|gap| json!({"from_ts": gap.from_ms, "to_ts": gap.to_ms}))
            .collect();
        let mut table = read_table(read, &asked, &names);
        let (rows, next) = page(table.rows, query.cursor.as_deref(), format.row_limit())?;
        table.rows = rows;
        meta.truncated_at = next.is_some().then_some("limit");
        meta.next_cursor = next;
        let mut response = table.response(format, &meta)?;
        if format == Format::Json {
            response = with_gaps(table.json_rows(), gaps, &meta);
        }
        Ok(response)
    };
    respond(&id, answered.await)
}

fn with_gaps(rows: Value, gaps: Vec<Value>, meta: &Meta) -> Response {
    answer(json!({"rows": rows, "gaps": gaps}), meta)
}

#[derive(Debug, Deserialize)]
pub struct SnapshotQuery {
    security_id: Option<String>,
    key: Option<String>,
    fields: Option<String>,
    ts: String,
    origin: Option<String>,
    allow_untrusted: Option<String>,
}

fn value_json(value: &FeedValue) -> Value {
    match value {
        FeedValue::Price(price) => json!(price),
        FeedValue::Quantity(quantity) => json!(quantity),
        FeedValue::Depth(levels) => Value::Array(levels.iter().map(depth_level).collect()),
    }
}

pub async fn snapshot(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Query(query): Query<SnapshotQuery>,
) -> Response {
    let answered = async {
        let given = addresses(query.security_id.as_deref(), query.key.as_deref());
        let instruments = resolved(&state, &given, query.origin.as_deref(), SNAPSHOT_SECURITIES)?;
        let (asked, names) = asked_of(instruments, query.fields.as_deref())?;
        let ts_ms = parse_instant(&query.ts)?;
        let allow = untrusted_allowed(query.allow_untrusted.as_deref());
        let feed = state.feed()?;
        let (answer_rows, asked) =
            blocking(move || Ok((feed.snapshot(&asked, ts_ms, allow)?, asked))).await?;
        let rows: Vec<Value> = asked
            .iter()
            .zip(&answer_rows.latest)
            .map(|(one, latest)| {
                let mut fields = Map::new();
                for (name, known) in names.iter().zip(latest) {
                    if let Some((value_ts, value)) = known {
                        let cell = json!({"value": value_json(value), "value_ts": value_ts});
                        fields.insert(name.clone(), cell);
                    }
                }
                let mut row = json!({"key": one.instrument.key.spelling(), "fields": fields});
                if let Some(security_id) = one.instrument.security_id {
                    row["security_id"] = json!(security_id);
                }
                row
            })
            .collect();
        let source = if answer_rows.stored {
            "store"
        } else {
            "archive"
        };
        let mut meta = Meta::new(source, &id);
        meta.origin = origin_name(&asked);
        meta.axis_untrusted = answer_rows.axis_untrusted;
        meta.as_of_ts = Some(ts_ms);
        Ok(answer(Value::Array(rows), &meta))
    };
    respond(&id, answered.await)
}

#[derive(Debug, Deserialize)]
pub struct ChainParams {
    underlying: String,
    ts: String,
    strikes: Option<String>,
    greeks: Option<String>,
    allow_untrusted: Option<String>,
}

fn chain_cell(cell: &ChainCell) -> Value {
    let mut object = Map::new();
    for (column, price) in &cell.prices {
        if let Some(price) = price {
            object.insert(column.name().to_string(), json!(price));
        }
    }
    for (column, quantity) in &cell.quantities {
        object.insert(column.name().to_string(), json!(quantity));
    }
    if let Some(greeks) = &cell.greeks {
        for (name, value) in [
            ("iv", greeks.iv),
            ("delta", greeks.delta),
            ("gamma", greeks.gamma),
            ("theta", greeks.theta),
            ("vega", greeks.vega),
            ("rho", greeks.rho),
        ] {
            object.insert(name.to_string(), json!(value));
        }
    }
    Value::Object(object)
}

fn chain_json(chain: &ChainAnswer) -> Value {
    let strikes: Vec<Value> = chain
        .strikes
        .iter()
        .map(|row| {
            json!({
                "strike_paise": row.strike_paise,
                "ce": chain_cell(&row.call),
                "pe": chain_cell(&row.put),
            })
        })
        .collect();
    let mut data = json!({
        "ts": chain.ts_ms,
        "expiry": chain.expiry.to_string(),
        "strikes": strikes,
    });
    if let Some(spot) = chain.spot_paise {
        data["spot_paise"] = json!(spot);
    }
    if let Some(vix) = chain.vix_x100 {
        data["vix_x100"] = json!(vix);
    }
    if let Some(forward) = chain.forward_paise {
        data["forward_paise"] = json!(forward);
    }
    data
}

pub async fn chain(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Query(query): Query<ChainParams>,
) -> Response {
    let answered = async {
        let underlying = Underlying::from_name(&query.underlying).ok_or_else(|| {
            FeedError::BadRequest(format!("{} is not an underlying", query.underlying))
        })?;
        let asked = ChainQuery {
            underlying,
            ts_ms: parse_instant(&query.ts)?,
            strikes: Strikes::parse(query.strikes.as_deref().unwrap_or("all"))?,
            greeks: query.greeks.as_deref() == Some("1"),
            allow_untrusted: untrusted_allowed(query.allow_untrusted.as_deref()),
        };
        let (feed, tables) = (state.feed()?, state.tables());
        let chain = blocking(move || feed.chain(&asked, &tables.rates, &tables.sessions)).await?;
        let mut meta = Meta::new(if chain.stored { "store" } else { "archive" }, &id);
        meta.origin = Some(Origin::Chain(underlying).name());
        meta.axis_untrusted = chain.axis_untrusted;
        meta.as_of_ts = Some(asked.ts_ms);
        Ok(answer(chain_json(&chain), &meta))
    };
    respond(&id, answered.await)
}

#[derive(Debug, Deserialize)]
pub struct CandlesParams {
    security_id: Option<String>,
    key: Option<String>,
    timeframe: String,
    from: String,
    to: String,
    source: Option<String>,
    origin: Option<String>,
    format: Option<String>,
    allow_untrusted: Option<String>,
    cursor: Option<String>,
}

fn candle_table(candles: &Candles, instruments: &[(Instrument, Origin)]) -> Table {
    let columns = [
        ("ts_close", ColumnKind::Unsigned),
        ("open_paise", ColumnKind::Signed),
        ("high_paise", ColumnKind::Signed),
        ("low_paise", ColumnKind::Signed),
        ("close_paise", ColumnKind::Signed),
        ("volume", ColumnKind::Unsigned),
        ("gapped", ColumnKind::Unsigned),
        ("partial", ColumnKind::Unsigned),
    ]
    .map(|(name, kind)| (name.to_string(), kind))
    .to_vec();
    let rows = candles
        .rows
        .iter()
        .map(|candle| {
            let (instrument, _) = &instruments[candle.instrument];
            let bar = candle.bar;
            TableRow {
                ts_ms: bar.start * 1000,
                security_id: instrument.security_id,
                key: instrument.key.spelling(),
                cells: vec![
                    Cell::Unsigned(bar.end * 1000),
                    Cell::Signed(bar.open),
                    Cell::Signed(bar.high),
                    Cell::Signed(bar.low),
                    Cell::Signed(bar.close),
                    bar.volume.map_or(Cell::Absent, Cell::Unsigned),
                    Cell::Unsigned(u64::from(bar.gapped)),
                    Cell::Unsigned(u64::from(bar.partial)),
                ],
            }
        })
        .collect();
    Table {
        time_column: "ts_open",
        columns,
        rows,
    }
}

pub async fn candles(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    headers: HeaderMap,
    Query(query): Query<CandlesParams>,
) -> Response {
    let answered = async {
        if query.source.as_deref().unwrap_or("candles") != "derived" {
            return Err(FeedError::Unconfigured("no candle data".to_string()));
        }
        let format = Format::of(query.format.as_deref(), &headers)?;
        let given = addresses(query.security_id.as_deref(), query.key.as_deref());
        let instruments = resolved(&state, &given, query.origin.as_deref(), CANDLE_SECURITIES)?;
        let asked = CandleQuery {
            frame: CandleFrame::parse(&query.timeframe)?,
            from_ms: parse_instant(&query.from)?,
            to_ms: parse_instant(&query.to)?,
            allow_untrusted: untrusted_allowed(query.allow_untrusted.as_deref()),
        };
        let (feed, tables) = (state.feed()?, state.tables());
        let (candles, instruments) = blocking(move || {
            let candles = feed.candles(&instruments, asked, &tables.sessions)?;
            Ok((candles, instruments))
        })
        .await?;
        let mut table = candle_table(&candles, &instruments);
        let mut meta = Meta::new("derived", &id);
        meta.axis_untrusted = candles.axis_untrusted;
        meta.as_of_ts = Some(asked.to_ms);
        let (rows, next) = page(table.rows, query.cursor.as_deref(), format.row_limit())?;
        table.rows = rows;
        meta.truncated_at = next.is_some().then_some("limit");
        meta.next_cursor = next;
        table.response(format, &meta)
    };
    respond(&id, answered.await)
}

#[derive(Debug, Deserialize)]
pub struct UnderlyingsParams {
    from: Option<String>,
    to: Option<String>,
    allow_untrusted: Option<String>,
}

pub async fn underlyings(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Query(query): Query<UnderlyingsParams>,
) -> Response {
    let answered = async {
        let asked = CatalogueQuery {
            from: query.from.as_deref().map(date_of).transpose()?,
            to: query.to.as_deref().map(date_of).transpose()?,
            include_untrusted_days: untrusted_allowed(query.allow_untrusted.as_deref()),
        };
        if asked.from.zip(asked.to).is_some_and(|(from, to)| from > to) {
            return Err(FeedError::BadTime("from is after to".to_string()));
        }
        let (feed, listing, tables) = (state.feed()?, state.listing()?, state.tables());
        let data = blocking(move || catalogue(&feed, &listing, &tables, &asked)).await?;
        Ok(answer(data, &Meta::new("archive", &id)))
    };
    respond(&id, answered.await)
}

#[derive(Debug, Deserialize)]
pub struct InstrumentsParams {
    q: Option<String>,
    kind: Option<String>,
    underlying: Option<String>,
    expiry: Option<String>,
    date: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
}

fn instrument_json(row: &InstrumentRow) -> Value {
    let key = &row.instrument.key;
    let mut object = json!({
        "key": key.spelling(),
        "kind": key.kind().prefix(),
        "exchange": key.exchange_code(),
        "underlying": key.symbol(),
        "has_seconds": true,
        "candle_timeframes": [],
    });
    if let Some(id) = row.instrument.security_id {
        object["security_id"] = json!(id);
    }
    if let Some(expiry) = key.expiry() {
        object["expiry"] = json!(expiry.to_string());
    }
    if let Some(side) = key.side() {
        object["strike_paise"] = json!(key.strike_paise());
        object["option_type"] = json!(match side {
            ssp_core::archive::chain::columns::Side::Call => "CE",
            ssp_core::archive::chain::columns::Side::Put => "PE",
        });
    }
    if let Some(first) = row.first_date {
        object["first_date"] = json!(first.to_string());
    }
    if let Some(last) = row.last_date {
        object["last_date"] = json!(last.to_string());
    }
    object
}

pub async fn instruments(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Query(query): Query<InstrumentsParams>,
) -> Response {
    let answered = async {
        let after = query
            .cursor
            .as_deref()
            .map(|text| {
                text.parse()
                    .map_err(|_| FeedError::BadRequest(format!("{text} is not a cursor")))
            })
            .transpose()?;
        let asked = InstrumentQuery {
            q: query.q.clone(),
            kind: query.kind.as_deref().map(KindFilter::parse).transpose()?,
            underlying: query.underlying.clone(),
            expiry: query.expiry.as_deref().map(date_of).transpose()?,
            date: query.date.as_deref().map(date_of).transpose()?,
            limit: query.limit.unwrap_or(LIST_LIMIT).min(LIST_LIMIT),
            after,
        };
        let found = state.feed()?.instruments(&asked);
        let mut meta = Meta::new("archive", &id);
        meta.next_cursor = found.next_after.map(|after| after.to_string());
        meta.truncated_at = meta.next_cursor.is_some().then_some("limit");
        let rows = found.rows.iter().map(instrument_json).collect();
        Ok(answer(Value::Array(rows), &meta))
    };
    respond(&id, answered.await)
}

pub async fn instrument(
    State(state): State<FeedState>,
    Extension(id): Extension<RequestId>,
    Path(address): Path<String>,
) -> Response {
    let answered = async {
        let (row, token) = state.feed()?.instrument(&address)?;
        let mut object = instrument_json(&row);
        if let Some(token) = token {
            object["broker_token"] = json!(token);
        }
        Ok(answer(object, &Meta::new("archive", &id)))
    };
    respond(&id, answered.await)
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/routes.rs"]
mod tests;
