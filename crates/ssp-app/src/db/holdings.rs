use sqlx::PgPool;
use sqlx::types::Json;
use ssp_core::feed::instruments::Spans;
use ssp_core::instrument::InstrumentKey;
use ssp_core::scan::Holding;
use time::Date;

pub async fn spans(pool: &PgPool, keys: &[InstrumentKey]) -> sqlx::Result<Spans> {
    if keys.is_empty() {
        return Ok(Spans::new());
    }
    let texts: Vec<String> = keys.iter().map(ToString::to_string).collect();
    let rows: Vec<(String, Date, Date)> = sqlx::query_as(
        "select asked.key, min(days.date), max(days.date) from source_days days \
         cross join lateral jsonb_array_elements(days.holdings) as held \
         join unnest($1::text[]) as asked(key) on asked.key = held ->> 'key' \
         where days.kind = 'archive_matrix' and days.state = 'accepted' group by asked.key",
    )
    .bind(&texts)
    .fetch_all(pool)
    .await?;
    let parsed = rows.into_iter().filter_map(|(key, first, last)| {
        let key = InstrumentKey::parse(&key).ok()?;
        Some((key, (first, last)))
    });
    Ok(parsed.collect())
}

pub async fn holding(
    pool: &PgPool,
    key: &InstrumentKey,
    on: Option<Date>,
) -> sqlx::Result<Option<(Date, Holding)>> {
    let row: Option<(Date, Json<Holding>)> = sqlx::query_as(
        "select date, held from source_days, jsonb_array_elements(holdings) held \
         where kind = 'archive_matrix' and state = 'accepted' \
         and holdings @> jsonb_build_array(jsonb_build_object('key', $1::text)) \
         and held ->> 'key' = $1 and ($2::date is null or date = $2) \
         order by date desc, source limit 1",
    )
    .bind(key.to_string())
    .bind(on)
    .fetch_optional(pool)
    .await?;
    Ok(row.map(|(date, Json(holding))| (date, holding)))
}

pub async fn held_on(pool: &PgPool, date: Date, name: &str) -> sqlx::Result<Vec<Holding>> {
    let rows: Vec<(Json<Holding>,)> = sqlx::query_as(
        "select held from source_days, jsonb_array_elements(holdings) held \
         where kind = 'archive_matrix' and state = 'accepted' and date = $1 \
         and split_part(held ->> 'key', ':', 3) = $2 order by source",
    )
    .bind(date)
    .bind(name)
    .fetch_all(pool)
    .await?;
    Ok(rows.into_iter().map(|(Json(holding),)| holding).collect())
}
