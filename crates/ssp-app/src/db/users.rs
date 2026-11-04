use crate::db::page::{Cursor, Page, PageRequest};
use sqlx::{FromRow, PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

pub const ADMIN: &str = "admin";
pub const USER: &str = "user";

#[derive(Debug, Clone, PartialEq, Eq, FromRow)]
pub struct UserRow {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub role: String,
    pub password_hash: String,
    pub must_change_password: bool,
    pub active: bool,
    pub storage_quota_bytes: Option<i64>,
    pub created_at: OffsetDateTime,
    pub last_login_at: Option<OffsetDateTime>,
}

impl UserRow {
    pub fn is_admin(&self) -> bool {
        self.role == ADMIN
    }
}

#[derive(Debug, Clone)]
pub struct NewUser<'a> {
    pub username: &'a str,
    pub email: &'a str,
    pub role: &'a str,
    pub password_hash: &'a str,
    pub must_change_password: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum InsertError {
    #[error("the username or the email is taken")]
    Taken,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

macro_rules! user_columns {
    () => {
        "id, username, email, role, password_hash, must_change_password, active, \
         storage_quota_bytes, created_at, last_login_at"
    };
}

pub async fn admin_exists(pool: &PgPool) -> sqlx::Result<bool> {
    sqlx::query_scalar("select exists (select 1 from users where role = 'admin')")
        .fetch_one(pool)
        .await
}

pub async fn insert(
    connection: &mut PgConnection,
    user: &NewUser<'_>,
    at: OffsetDateTime,
) -> Result<UserRow, InsertError> {
    let inserted = sqlx::query_as(concat!(
        "insert into users (id, username, email, role, password_hash, must_change_password, \
         active, created_at, updated_at) values ($1, $2, $3, $4, $5, $6, true, $7, $7) \
         returning ",
        user_columns!()
    ))
    .bind(Uuid::now_v7())
    .bind(user.username)
    .bind(user.email)
    .bind(user.role)
    .bind(user.password_hash)
    .bind(user.must_change_password)
    .bind(at)
    .fetch_one(connection)
    .await;
    match inserted {
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => Err(InsertError::Taken),
        other => Ok(other?),
    }
}

pub async fn by_username(pool: &PgPool, username: &str) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as(concat!(
        "select ",
        user_columns!(),
        " from users where username = $1"
    ))
    .bind(username)
    .fetch_optional(pool)
    .await
}

pub async fn by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as(concat!(
        "select ",
        user_columns!(),
        " from users where id = $1"
    ))
    .bind(id)
    .fetch_optional(pool)
    .await
}

pub async fn the_admin(pool: &PgPool) -> sqlx::Result<Option<UserRow>> {
    sqlx::query_as(concat!(
        "select ",
        user_columns!(),
        " from users where role = 'admin'"
    ))
    .fetch_optional(pool)
    .await
}

pub async fn set_email(
    connection: &mut PgConnection,
    id: Uuid,
    email: &str,
    at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query("update users set email = $2, updated_at = $3 where id = $1")
        .bind(id)
        .bind(email)
        .bind(at)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn set_quota(
    connection: &mut PgConnection,
    id: Uuid,
    quota: Option<i64>,
    at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query("update users set storage_quota_bytes = $2, updated_at = $3 where id = $1")
        .bind(id)
        .bind(quota)
        .bind(at)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn set_active(
    connection: &mut PgConnection,
    id: Uuid,
    active: bool,
    at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query("update users set active = $2, updated_at = $3 where id = $1")
        .bind(id)
        .bind(active)
        .bind(at)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn set_password(
    connection: &mut PgConnection,
    id: Uuid,
    password_hash: &str,
    must_change_password: bool,
    at: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "update users set password_hash = $2, must_change_password = $3, updated_at = $4 \
         where id = $1",
    )
    .bind(id)
    .bind(password_hash)
    .bind(must_change_password)
    .bind(at)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn signed_in(pool: &PgPool, id: Uuid, at: OffsetDateTime) -> sqlx::Result<()> {
    sqlx::query("update users set last_login_at = $2 where id = $1")
        .bind(id)
        .bind(at)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn list(pool: &PgPool, request: &PageRequest) -> sqlx::Result<Page<UserRow>> {
    let (after_at, after_id) = request.after();
    let rows: Vec<UserRow> = sqlx::query_as(concat!(
        "select ",
        user_columns!(),
        " from users where (created_at, id) > ($1, $2) order by created_at, id limit $3"
    ))
    .bind(after_at)
    .bind(after_id)
    .bind(request.fetch_limit())
    .fetch_all(pool)
    .await?;
    let total: i64 = sqlx::query_scalar("select count(*) from users")
        .fetch_one(pool)
        .await?;
    Ok(Page::from_rows(rows, request, total, |row| Cursor {
        at: row.created_at,
        id: row.id,
    }))
}
