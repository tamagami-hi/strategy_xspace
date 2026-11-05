use crate::envelope::{Failure, Meta, Params, RequestId, answer};
use crate::format::{Cell, ColumnKind, Format, JsonRows, Table, TableRow};
use crate::http::{FeedState, blocking};
use axum::Extension;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use ssp_core::archive::chain::columns::Column;
use ssp_core::feed::FeedError;
use ssp_core::feed::address::{Instrument, Origin};
use ssp_core::feed::field::Field;
use ssp_core::feed::page::{Page, Position};
use ssp_core::feed::series::{Asked, Level, Range, Read, Value as FeedValue};
use ssp_core::feed::time::parse_instant;

const SECONDS_SECURITIES: usize = 50;
const SNAPSHOT_SECURITIES: usize = 200;

pub(crate) fn respond(id: &RequestId, answered: Result<Response, FeedError>) -> Response {
    answered.unwrap_or_else(|error| Failure::of(&error, id).into_response())
}

pub(crate) fn untrusted_allowed(text: Option<&str>) -> bool {
    text == Some("1")
}

pub(crate) fn addresses(security_id: Option<&str>, key: Option<&str>) -> Vec<String> {
    [security_id, key]
        .into_iter()
        .flatten()
        .flat_map(|list| list.split(','))
        .filter(|one| !one.is_empty())
        .map(str::to_string)
        .collect()
}

pub(crate) fn resolved(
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

pub(crate) fn asked_of(
    instruments: Vec<(Instrument, Origin)>,
    fields: Option<&str>,
) -> Result<(Vec<Asked>, Vec<String>), FeedError> {
    let names: Vec<String> = fields
        .ok_or_else(|| FeedError::BadRequest("fields is required".to_string()))?
        .split(',')
        .map(str::to_string)
        .collect();
    if let Some(at) = (1..names.len()).find(|at| names[..*at].contains(&names[*at])) {
        return Err(FeedError::BadRequest(format!(
            "fields names {} twice",
            names[at]
        )));
    }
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

pub(crate) fn page<T>(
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

pub(crate) fn read_table(read: Read, asked: &[Asked], names: &[String]) -> Table {
    let columns = names
        .iter()
        .zip(&asked[0].fields)
        .map(|(name, field)| (name.clone(), kind_of(*field)))
        .collect();
    let rows = read
        .rows
        .into_iter()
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
    Params(query): Params<SecondsQuery>,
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
        let page = Page {
            after: query.cursor.as_deref().map(Position::parse).transpose()?,
            rows: format.row_limit(),
            bytes: state.limits.page_bytes(),
        };
        let feed = state.feed()?;
        let (read, asked) =
            blocking(move || Ok((feed.read_page(&asked, range, page)?, asked))).await?;
        let mut meta = Meta::new(if read.stored { "store" } else { "archive" }, &id);
        meta.origin = origin_name(&asked);
        meta.axis_untrusted = read.axis_untrusted;
        meta.as_of_ts = Some(range.to_ms);
        let gaps: Vec<Value> = read
            .gaps
            .iter()
            .map(|gap| json!({"from_ts": gap.from_ms, "to_ts": gap.to_ms}))
            .collect();
        meta.truncated_at = read.next.is_some().then_some("limit");
        meta.next_cursor = read.next.map(Position::cursor);
        let table = read_table(read, &asked, &names);
        if format == Format::Json {
            let rows = table.json_rows();
            return Ok(answer(Seconds { rows, gaps }, &meta));
        }
        table.response(format, &meta)
    };
    respond(&id, answered.await)
}

#[derive(Serialize)]
struct Seconds<'a> {
    rows: JsonRows<'a>,
    gaps: Vec<Value>,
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
    Params(query): Params<SnapshotQuery>,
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

#[cfg(test)]
#[path = "../../../tests/unit/feed/routes.rs"]
mod tests;
