use super::{NAME_CHARS, VersionRow};
use crate::db::caller::Caller;
use crate::db::notifications::Party;
use crate::db::share_events::{self, STRATEGY_COPIED, ShareEvent, Subject, Target, actor};
use sqlx::{FromRow, PgConnection};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug)]
pub struct CopyTo<'a> {
    pub source: Uuid,
    pub grantee_username: &'a str,
    pub version: Option<i32>,
}

#[derive(Debug, FromRow)]
struct Source {
    name: String,
    description: Option<String>,
    latest_version: i32,
}

#[derive(Debug, thiserror::Error)]
pub enum CopyError {
    #[error("no strategy or stored version of the caller's has that id")]
    NotFound,
    #[error("no active account has that username")]
    NoSuchUser,
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

fn name_of(source: &str, index: u64) -> String {
    let suffix = match index {
        0 => String::new(),
        1 => " (copy)".to_string(),
        other => format!(" (copy {other})"),
    };
    let mut name: String = source
        .chars()
        .take(NAME_CHARS - suffix.chars().count())
        .collect();
    name.push_str(&suffix);
    name
}

pub async fn copy(
    connection: &mut PgConnection,
    caller: &Caller,
    requested: &CopyTo<'_>,
    now: OffsetDateTime,
) -> Result<Uuid, CopyError> {
    let source: Source = sqlx::query_as(
        "select name, description, latest_version from strategies \
         where id = $1 and owner_id = $2 and removed_at is null for share",
    )
    .bind(requested.source)
    .bind(caller.id)
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(CopyError::NotFound)?;
    let (receiver, receiver_username): (Uuid, String) = sqlx::query_as(
        "select id, username from users where username = $1 and active for no key update",
    )
    .bind(requested.grantee_username.trim().to_lowercase())
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(CopyError::NoSuchUser)?;
    let version: VersionRow = sqlx::query_as(
        "select version, spec, schema_version, created_at from strategy_versions \
         where strategy_id = $1 and owner_id = $2 and version = $3",
    )
    .bind(requested.source)
    .bind(caller.id)
    .bind(requested.version.unwrap_or(source.latest_version))
    .fetch_optional(&mut *connection)
    .await?
    .ok_or(CopyError::NotFound)?;
    let mut index = 0;
    loop {
        let name = name_of(&source.name, index);
        let inserted: Option<Uuid> = sqlx::query_scalar(
            "insert into strategies (id, owner_id, name, description, latest_version, archived, \
             copied_from_strategy_id, copied_from_version, created_at, updated_at) \
             values ($1, $2, $3, $4, 1, false, $5, $6, $7, $7) \
             on conflict (owner_id, name) do nothing returning id",
        )
        .bind(Uuid::now_v7())
        .bind(receiver)
        .bind(&name)
        .bind(&source.description)
        .bind(requested.source)
        .bind(version.version)
        .bind(now)
        .fetch_optional(&mut *connection)
        .await?;
        if let Some(id) = inserted {
            sqlx::query(
                "insert into strategy_versions (strategy_id, version, owner_id, created_at, \
                 created_by, spec, schema_version) values ($1, 1, $2, $3, $4, $5, $6)",
            )
            .bind(id)
            .bind(receiver)
            .bind(now)
            .bind(caller.id)
            .bind(&version.spec)
            .bind(version.schema_version)
            .execute(&mut *connection)
            .await?;
            let event = ShareEvent {
                kind: STRATEGY_COPIED,
                owner: actor(caller),
                receiver: Party {
                    id: receiver,
                    username: &receiver_username,
                },
                subject: Subject {
                    kind: "strategy",
                    id,
                    name: &name,
                },
                target: Target {
                    kind: "strategy",
                    id: requested.source,
                },
                copied_version: Some(version.version),
            };
            share_events::record(connection, caller, &event, now).await?;
            return Ok(id);
        }
        index += 1;
    }
}
