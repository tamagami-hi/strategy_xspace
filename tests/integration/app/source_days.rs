use crate::db::TestDatabase;
use sqlx::{AssertSqlSafe, PgPool};

async fn code_of(pool: &PgPool, statement: &str) -> Option<String> {
    match sqlx::query(AssertSqlSafe(statement.to_string()))
        .execute(pool)
        .await
    {
        Ok(_) => None,
        Err(error) => error
            .as_database_error()
            .and_then(|error| error.code())
            .map(|code| code.into_owned()),
    }
}

const ACCEPTED: &str = "insert into source_days (date, source, kind, state, scanned_at) \
                        values ('2026-10-29', 'INDICES/NIFTY', 'archive_chain', 'accepted', now())";

#[tokio::test]
async fn the_table_refuses_a_second_row_a_reason_on_an_accepted_day_and_a_chain_s_holdings() {
    let (database, pool) = TestDatabase::migrated().await;
    assert_eq!(code_of(&pool, ACCEPTED).await, None);
    assert_eq!(code_of(&pool, ACCEPTED).await.as_deref(), Some("23505"));
    let with_reason = "insert into source_days (date, source, kind, state, reason, scanned_at) \
                       values ('2026-10-30', 'INDICES/NIFTY', 'archive_chain', 'accepted', \
                       'unclassified', now())";
    assert_eq!(code_of(&pool, with_reason).await.as_deref(), Some("23514"));
    let refused_bare = "insert into source_days (date, source, kind, state, scanned_at) \
                        values ('2026-10-30', 'INDICES/NIFTY', 'archive_chain', 'refused', now())";
    assert_eq!(code_of(&pool, refused_bare).await.as_deref(), Some("23514"));
    let chain_holdings = "insert into source_days (date, source, kind, state, scanned_at, \
                          holdings) values ('2026-10-30', 'INDICES/NIFTY', 'archive_chain', \
                          'accepted', now(), '[]')";
    assert_eq!(
        code_of(&pool, chain_holdings).await.as_deref(),
        Some("23514")
    );
    let matrix_holdings = "insert into source_days (date, source, kind, state, scanned_at, \
                           holdings) values ('2026-10-30', 'STOCKS', 'archive_matrix', \
                           'accepted', now(), '[]')";
    assert_eq!(code_of(&pool, matrix_holdings).await, None);
    let no_frames = "insert into source_days (date, source, kind, state, frames, scanned_at) \
                     values ('2026-10-31', 'STOCKS', 'archive_matrix', 'accepted', -1, now())";
    assert_eq!(code_of(&pool, no_frames).await.as_deref(), Some("23514"));
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_market_scan_job_row_is_accepted() {
    let (database, pool) = TestDatabase::migrated().await;
    let job = "insert into jobs (id, kind, target, status, created_at) \
               values (gen_random_uuid(), 'market_scan', '{}', 'queued', now())";
    assert_eq!(code_of(&pool, job).await, None);
    database.drop(Some(pool)).await;
}
