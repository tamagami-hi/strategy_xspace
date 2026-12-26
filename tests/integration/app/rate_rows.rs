use crate::db::TestDatabase;
use serde_json::json;
use sqlx::PgPool;
use ssp_app::db::rate_rows;
use time::macros::{date, datetime};
use uuid::Uuid;

const CHECK_VIOLATION: &str = "23514";
const PREVIOUS_RATES: &str = "select r.id, r.effective_from, r.rate_ppb, r.entered_by, \
    u.username as entered_by_username, r.entered_at, r.note \
    from risk_free_rates r join users u on u.id = r.entered_by";
const PREVIOUS_TABLE: &str =
    "select id, effective_from, rate_ppb from risk_free_rates order by effective_from, id";
const PREVIOUS_INSERT: &str = "insert into risk_free_rates \
    (effective_from, rate_ppb, entered_by, entered_at, note) values ($1, $2, $3, $4, $5)";

type PreviousRate = (
    i64,
    time::Date,
    i64,
    Uuid,
    String,
    time::OffsetDateTime,
    Option<String>,
);

fn sqlstate(error: sqlx::Error) -> String {
    error
        .as_database_error()
        .and_then(|database| database.code())
        .map(|code| code.into_owned())
        .unwrap_or_default()
}

async fn admin(pool: &PgPool) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into users (id, username, email, role, password_hash, must_change_password, \
         active) values ($1, 'operator', 'operator@example.com', 'admin', 'hash', false, true)",
    )
    .bind(id)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn previous_insert(pool: &PgPool, effective_from: time::Date, by: Uuid) -> sqlx::Result<()> {
    sqlx::query(PREVIOUS_INSERT)
        .bind(effective_from)
        .bind(52_500_000_i64)
        .bind(by)
        .bind(datetime!(2026-12-01 10:00 UTC))
        .bind(Some("the previous release"))
        .execute(pool)
        .await
        .map(|_| ())
}

async fn imported(pool: &PgPool, effective_from: time::Date) -> i64 {
    let mut connection = pool.acquire().await.unwrap();
    let evidence = json!({ "previous_pct": 5.25 });
    let now = datetime!(2026-12-08 11:00 UTC);
    rate_rows::insert_imported(
        &mut connection,
        effective_from,
        55_000_000,
        "RBI",
        &evidence,
        now,
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn the_rows_of_the_previous_schema_become_the_admins() {
    let database = TestDatabase::empty().await;
    let mut early = sqlx::migrate!("../../migrations");
    let before: Vec<_> = early
        .migrations
        .iter()
        .filter(|migration| migration.version < 14)
        .cloned()
        .collect();
    early.migrations = before.into();
    let pool = PgPool::connect(&database.url).await.unwrap();
    early.run(&pool).await.unwrap();
    let by = admin(&pool).await;
    previous_insert(&pool, date!(2025 - 12 - 05), by)
        .await
        .unwrap();
    ssp_app::db::connect_and_migrate(&database.url)
        .await
        .unwrap()
        .close()
        .await;
    let rows = rate_rows::rates(&pool).await.unwrap();
    assert_eq!(rows.len(), 1);
    let row = &rows[0];
    assert_eq!(
        (row.source.as_str(), row.entered_by),
        (rate_rows::ADMIN, Some(by))
    );
    assert_eq!(row.entered_by_username.as_deref(), Some("operator"));
    assert_eq!((row.verified_at, row.evidence.is_none()), (None, true));
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn the_previous_release_still_enters_and_reads_every_rate() {
    let (database, pool) = TestDatabase::migrated().await;
    let by = admin(&pool).await;
    previous_insert(&pool, date!(2025 - 12 - 05), by)
        .await
        .unwrap();
    imported(&pool, date!(2026 - 10 - 07)).await;
    let priced: Vec<(i64, time::Date, i64)> = sqlx::query_as(PREVIOUS_TABLE)
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(
        priced.len(),
        2,
        "the previous release prices with both rows"
    );
    let listed: Vec<PreviousRate> = sqlx::query_as(PREVIOUS_RATES)
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(listed.len(), 1, "its admin list hides the imported row");
    assert_eq!(listed[0].4, "operator");
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn an_imported_row_is_nobodys_and_an_admins_row_is_someones() {
    let (database, pool) = TestDatabase::migrated().await;
    let by = admin(&pool).await;
    let id = imported(&pool, date!(2026 - 10 - 07)).await;
    let row = rate_rows::rate(&pool, id).await.unwrap().unwrap();
    assert_eq!((row.source.as_str(), row.entered_by), ("rbi_import", None));
    assert_eq!(row.evidence.unwrap().0["previous_pct"], 5.25);
    let with_a_user = sqlx::query(
        "insert into risk_free_rates (effective_from, rate_ppb, source, entered_by, entered_at) \
         values ('2026-12-04', 60000000, 'rbi_import', $1, now())",
    )
    .bind(by)
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(with_a_user), CHECK_VIOLATION);
    let without = sqlx::query(
        "insert into risk_free_rates (effective_from, rate_ppb, source, entered_at) \
         values ('2026-12-04', 60000000, 'admin', now())",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(without), CHECK_VIOLATION);
    let unknown = sqlx::query(
        "insert into risk_free_rates (effective_from, rate_ppb, source, entered_at) \
         values ('2026-12-04', 60000000, 'website', now())",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(unknown), CHECK_VIOLATION);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_correction_clears_a_verification_and_the_admins_own_row_takes_one() {
    let (database, pool) = TestDatabase::migrated().await;
    let by = admin(&pool).await;
    let id = imported(&pool, date!(2026 - 10 - 07)).await;
    let mut connection = pool.acquire().await.unwrap();
    let at = datetime!(2026-12-08 12:00 UTC);
    assert!(
        rate_rows::verify_rate(&mut connection, id, by, at)
            .await
            .unwrap()
    );
    let row = rate_rows::rate(&pool, id).await.unwrap().unwrap();
    assert_eq!(
        (row.verified_by_username.as_deref(), row.verified_at),
        (Some("operator"), Some(at))
    );
    assert!(
        rate_rows::correct_rate(&mut connection, id, 52_500_000, "RBI said 5.25", by)
            .await
            .unwrap()
    );
    let row = rate_rows::rate(&pool, id).await.unwrap().unwrap();
    assert_eq!(
        (row.source.as_str(), row.entered_by, row.rate_ppb),
        (rate_rows::ADMIN, Some(by), 52_500_000)
    );
    assert_eq!(row.verified_at, None);
    let again = datetime!(2026-12-09 12:00 UTC);
    assert!(
        rate_rows::verify_rate(&mut connection, id, by, again)
            .await
            .unwrap()
    );
    let row = rate_rows::rate(&pool, id).await.unwrap().unwrap();
    assert_eq!(
        (row.source.as_str(), row.verified_at),
        (rate_rows::ADMIN, Some(again))
    );
    drop(connection);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_rate_import_is_a_job_kind() {
    let (database, pool) = TestDatabase::migrated().await;
    let mut connection = pool.acquire().await.unwrap();
    let target = json!({ "asked_by": Uuid::now_v7() });
    let now = datetime!(2026-12-08 11:00 UTC);
    let kind = ssp_app::jobs::queue::Kind::RateImport;
    let job = ssp_app::jobs::queue::enqueue(&mut connection, None, kind, &target, now).await;
    assert_eq!(job.unwrap().kind, "rate_import");
    drop(connection);
    database.drop(Some(pool)).await;
}
