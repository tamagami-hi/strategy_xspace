use sqlx::{PgConnection, PgPool};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

pub type RiseKey = (String, Date);

pub async fn put_away(pool: &PgPool) -> sqlx::Result<Vec<RiseKey>> {
    sqlx::query_as("select symbol, day from lot_rises_put_away")
        .fetch_all(pool)
        .await
}

pub async fn insert(
    connection: &mut PgConnection,
    (symbol, day): (&str, Date),
    (by, now): (Uuid, OffsetDateTime),
) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar(
        "insert into lot_rises_put_away (symbol, day, put_away_by, put_away_at) \
         values ($1, $2, $3, $4) on conflict (symbol, day) do nothing returning id",
    )
    .bind(symbol)
    .bind(day)
    .bind(by)
    .bind(now)
    .fetch_optional(connection)
    .await
}
