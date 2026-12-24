use sqlx::PgPool;
use std::collections::HashMap;
use time::OffsetDateTime;

pub const REFUSED: &str = "mcp_refused";

pub type Target = (String, Option<String>);

pub async fn since(
    pool: &PgPool,
    from: OffsetDateTime,
) -> sqlx::Result<HashMap<Target, OffsetDateTime>> {
    let rows: Vec<(String, Option<String>, OffsetDateTime)> = sqlx::query_as(
        "select target_kind, target_id, max(at) from audit_events \
         where action = $1 and target_kind is not null and at > $2 \
         group by target_kind, target_id",
    )
    .bind(REFUSED)
    .bind(from)
    .fetch_all(pool)
    .await?;
    let told = rows.into_iter().map(|(kind, id, at)| ((kind, id), at));
    Ok(told.collect())
}
