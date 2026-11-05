use crate::envelope::{Meta, Params, RequestId};
use crate::format::{Cell, ColumnKind, Format, Table, TableRow};
use crate::held::Reading;
use crate::http::{FeedState, blocking};
use crate::routes::{addresses, page, resolved, respond, untrusted_allowed};
use axum::Extension;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use serde::Deserialize;
use ssp_core::feed::FeedError;
use ssp_core::feed::address::{Instrument, Origin};
use ssp_core::feed::candles::{Candle, CandleFrame, CandleQuery};
use ssp_core::feed::time::parse_instant;

const CANDLE_SECURITIES: usize = 20;
const CANDLE_HELD_BYTES: usize = 160;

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

fn candle_table(candles: &[Candle], instruments: &[(Instrument, Origin)]) -> Table {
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
    Extension(reading): Extension<Reading>,
    headers: HeaderMap,
    Params(query): Params<CandlesParams>,
) -> Response {
    let answered = async {
        match query.source.as_deref() {
            Some("derived") => {}
            None | Some("candles") => {
                return Err(FeedError::Unconfigured("no candle data".to_string()));
            }
            Some(other) => {
                return Err(FeedError::BadRequest(format!(
                    "{other} is neither candles nor derived"
                )));
            }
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
            let is_over = || reading.is_over();
            let candles = feed.candles_until(&instruments, asked, &tables.sessions, &is_over)?;
            Ok((candles, instruments))
        })
        .await?;
        let mut meta = Meta::new("derived", &id);
        let first = instruments.first().map(|(_, origin)| *origin);
        meta.origin = first
            .filter(|first| instruments.iter().all(|(_, origin)| origin == first))
            .map(Origin::name);
        meta.axis_untrusted = candles.axis_untrusted;
        meta.as_of_ts = Some(asked.to_ms);
        let held_rows = state.limits.page_bytes() / CANDLE_HELD_BYTES;
        let limit = held_rows.clamp(1, format.row_limit());
        let (rows, next) = page(candles.rows, query.cursor.as_deref(), limit)?;
        meta.truncated_at = next.is_some().then_some("limit");
        meta.next_cursor = next;
        candle_table(&rows, &instruments).response(format, &meta)
    };
    respond(&id, answered.await)
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/routes_candles.rs"]
mod tests;
