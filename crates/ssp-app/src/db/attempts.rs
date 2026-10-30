use sqlx::PgPool;
use time::{Duration, OffsetDateTime};

pub const WINDOW: Duration = Duration::minutes(15);
pub const USERNAME_FAILURES: i64 = 5;
pub const ADDRESS_FAILURES: i64 = 20;

pub async fn record(
    pool: &PgPool,
    username: &str,
    address: Option<&str>,
    success: bool,
    at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into login_attempts (username, address, success, at) values ($1, $2::inet, $3, $4)",
    )
    .bind(username)
    .bind(address)
    .bind(success)
    .bind(at)
    .execute(pool)
    .await?;
    Ok(())
}

const LOCKED_USERNAME: &str = "select exists (select 1 from login_attempts a \
    where a.username = $1 and not a.success and a.at > $2 and a.at <= $3 \
    and (select count(*) from login_attempts b where b.username = $1 and not b.success \
         and b.at > a.at - make_interval(secs => $4) and b.at <= a.at) >= $5)";

const LOCKED_ADDRESS: &str = "select exists (select 1 from login_attempts a \
    where a.address = $1::inet and not a.success and a.at > $2 and a.at <= $3 \
    and (select count(*) from login_attempts b where b.address = $1::inet and not b.success \
         and b.at > a.at - make_interval(secs => $4) and b.at <= a.at) >= $5)";

pub async fn locked(
    pool: &PgPool,
    username: &str,
    address: Option<&str>,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    let by_username = locked_by(pool, LOCKED_USERNAME, username, USERNAME_FAILURES, now).await?;
    let by_address = match address {
        Some(address) => locked_by(pool, LOCKED_ADDRESS, address, ADDRESS_FAILURES, now).await?,
        None => false,
    };
    Ok(by_username || by_address)
}

async fn locked_by(
    pool: &PgPool,
    query: &'static str,
    value: &str,
    failures: i64,
    now: OffsetDateTime,
) -> sqlx::Result<bool> {
    sqlx::query_scalar(query)
        .bind(value)
        .bind(now - WINDOW)
        .bind(now)
        .bind(WINDOW.whole_seconds() as f64)
        .bind(failures)
        .fetch_one(pool)
        .await
}
