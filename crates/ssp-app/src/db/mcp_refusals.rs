use sqlx::PgPool;
use std::collections::HashMap;
use time::OffsetDateTime;

pub const REFUSED: &str = "mcp_refused";

pub type Target = (String, Option<String>);
pub type Told = (Target, String);

pub async fn since(
    pool: &PgPool,
    from: OffsetDateTime,
) -> sqlx::Result<HashMap<Told, OffsetDateTime>> {
    let rows: Vec<(String, Option<String>, String, OffsetDateTime)> = sqlx::query_as(
        "select target_kind, target_id, detail ->> 'reason', max(at) from audit_events \
         where action = $1 and target_kind is not null and detail ? 'reason' and at > $2 \
         group by target_kind, target_id, detail ->> 'reason'",
    )
    .bind(REFUSED)
    .bind(from)
    .fetch_all(pool)
    .await?;
    let told = rows.into_iter();
    Ok(told
        .map(|(kind, id, reason, at)| (((kind, id), reason), at))
        .collect())
}
