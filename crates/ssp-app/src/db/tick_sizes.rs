use crate::db::tables::TablesError;
use crate::jobs::nse_freeze::{FreezeKey, NseTicks, keys_view};
use serde_json::{Value, json};
use sqlx::{FromRow, PgConnection, PgPool};
use ssp_core::costs::ticks::TickRow;
use ssp_core::tables::InstrumentKind;
use time::Date;

pub const NOTE: &str = "BidIntrvl: the tick NSE's F&O contract file gives every contract of the \
    underlying and kind";

#[derive(Debug, FromRow)]
struct Stored {
    id: i64,
    underlying: String,
    instrument_kind: String,
    tick_paise: i64,
    effective_from: Date,
}

pub fn view(added: u64, ticks: &NseTicks) -> Value {
    json!({ "added": added, "unknown": keys_view(&ticks.unknown) })
}

async fn in_force(
    connection: &mut PgConnection,
    key: &FreezeKey,
    day: Date,
) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar(
        "select tick_paise from tick_sizes where underlying = $1 \
         and instrument_kind = $2 and effective_from <= $3 order by effective_from desc limit 1",
    )
    .bind(&key.underlying)
    .bind(key.kind.name())
    .bind(day)
    .fetch_optional(connection)
    .await
}

pub async fn import(
    connection: &mut PgConnection,
    day: Date,
    source: &str,
    ticks: &NseTicks,
) -> sqlx::Result<u64> {
    let mut added = 0;
    for (key, tick_paise) in &ticks.paise {
        if in_force(connection, key, day).await? == Some(*tick_paise) {
            continue;
        }
        let written = sqlx::query(
            "insert into tick_sizes (underlying, instrument_kind, tick_paise, effective_from, \
             source, note) values ($1, $2, $3, $4, $5, $6) \
             on conflict (underlying, instrument_kind, effective_from) do update set \
             tick_paise = excluded.tick_paise, source = excluded.source, note = excluded.note",
        )
        .bind(&key.underlying)
        .bind(key.kind.name())
        .bind(tick_paise)
        .bind(day)
        .bind(source)
        .bind(NOTE)
        .execute(&mut *connection)
        .await?;
        added += written.rows_affected();
    }
    Ok(added)
}

pub async fn tick_rows(pool: &PgPool) -> Result<Vec<TickRow>, TablesError> {
    let rows: Vec<Stored> = sqlx::query_as(
        "select id, underlying, instrument_kind, tick_paise, effective_from from tick_sizes \
         order by underlying, instrument_kind, effective_from",
    )
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(|row| {
            let kind = InstrumentKind::from_name(&row.instrument_kind).ok_or_else(|| {
                TablesError::Unknown {
                    table: "tick_sizes",
                    id: row.id,
                    what: "instrument kind",
                    value: row.instrument_kind.clone(),
                }
            })?;
            Ok(TickRow {
                id: row.id,
                underlying: row.underlying,
                instrument_kind: kind,
                tick_paise: row.tick_paise,
                effective_from: row.effective_from,
            })
        })
        .collect()
}
