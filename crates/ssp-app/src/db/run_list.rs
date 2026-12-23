use crate::db::page::{Cursor, Order, Page, PageRequest};
use crate::db::runs::{RunRow, run_select};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, Copy, Default)]
pub struct Listed<'a> {
    pub strategy: Option<Uuid>,
    pub status: Option<&'a str>,
    pub named: Option<&'a str>,
}

macro_rules! listed_runs {
    () => {
        " where r.owner_id = $1 and r.kind = 'run' and ($2::uuid is null or r.strategy_id = $2) \
         and ($3::text is null or r.status = $3) and ($4::text is null \
         or strpos(lower(r.name), lower($4)) > 0 or strpos(lower(s.name), lower($4)) > 0)"
    };
}

const OLDEST_FIRST: &str = concat!(
    run_select!(),
    listed_runs!(),
    " and ($5::timestamptz is null or (r.created_at, r.id) > ($5, $6::uuid)) \
     order by r.created_at, r.id limit $7"
);

const NEWEST_FIRST: &str = concat!(
    run_select!(),
    listed_runs!(),
    " and ($5::timestamptz is null or (r.created_at, r.id) < ($5, $6::uuid)) \
     order by r.created_at desc, r.id desc limit $7"
);

pub async fn list(
    pool: &PgPool,
    owner: Uuid,
    listed: Listed<'_>,
    order: Order,
    request: &PageRequest,
) -> sqlx::Result<Page<RunRow>> {
    let rows: Vec<RunRow> = sqlx::query_as(order.either(OLDEST_FIRST, NEWEST_FIRST))
        .bind(owner)
        .bind(listed.strategy)
        .bind(listed.status)
        .bind(listed.named)
        .bind(request.cursor.map(|cursor| cursor.at))
        .bind(request.cursor.map(|cursor| cursor.id))
        .bind(request.fetch_limit())
        .fetch_all(pool)
        .await?;
    let total: i64 = sqlx::query_scalar(concat!(
        "select count(*) from runs r join strategies s on s.id = r.strategy_id",
        listed_runs!()
    ))
    .bind(owner)
    .bind(listed.strategy)
    .bind(listed.status)
    .bind(listed.named)
    .fetch_one(pool)
    .await?;
    let page = Page::from_rows(rows, request, total, |row| Cursor {
        at: row.created_at,
        id: row.id,
    });
    Ok(order.tagged(page))
}
