use crate::auth::session::SignedIn;
use crate::db::audit::{self, AuditEvent};
use serde_json::json;
use sqlx::PgPool;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller {
    pub id: Uuid,
    pub username: String,
    pub admin: bool,
    pub access_email: String,
    pub address: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReadAs {
    Owner,
    Grantee,
    Admin,
}

impl Caller {
    pub fn of(signed: &SignedIn) -> Self {
        Self {
            id: signed.user.id,
            username: signed.user.username.clone(),
            admin: signed.user.is_admin(),
            access_email: signed.access_email.clone(),
            address: signed.client.address.clone(),
        }
    }
}

impl ReadAs {
    pub fn may_write(self) -> bool {
        self == Self::Owner
    }
}

pub async fn strategy(
    pool: &PgPool,
    caller: &Caller,
    id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<Option<ReadAs>> {
    let owner: Option<(Uuid, String)> = sqlx::query_as(
        "select s.owner_id, u.username from strategies s join users u on u.id = s.owner_id \
         where s.id = $1 and s.removed_at is null",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let Some((owner_id, owner_username)) = owner else {
        return Ok(None);
    };
    if owner_id == caller.id {
        return Ok(Some(ReadAs::Owner));
    }
    if !caller.admin {
        return Ok(None);
    }
    opened(pool, caller, "strategy", id, &owner_username, now).await?;
    Ok(Some(ReadAs::Admin))
}

pub async fn run(
    pool: &PgPool,
    caller: &Caller,
    id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<Option<ReadAs>> {
    let found: Option<(Uuid, String, bool)> = sqlx::query_as(
        "select r.owner_id, u.username, exists (select 1 from shares s \
         where s.run_id = r.id and s.grantee_id = $2) \
         from runs r join users u on u.id = r.owner_id where r.id = $1",
    )
    .bind(id)
    .bind(caller.id)
    .fetch_optional(pool)
    .await?;
    let Some((owner_id, owner_username, shared)) = found else {
        return Ok(None);
    };
    if owner_id == caller.id {
        return Ok(Some(ReadAs::Owner));
    }
    if shared {
        return Ok(Some(ReadAs::Grantee));
    }
    if !caller.admin {
        return Ok(None);
    }
    opened(pool, caller, "run", id, &owner_username, now).await?;
    Ok(Some(ReadAs::Admin))
}

pub async fn sweep(
    pool: &PgPool,
    caller: &Caller,
    id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<Option<ReadAs>> {
    let found: Option<(Uuid, String)> = sqlx::query_as(
        "select s.owner_id, u.username from sweeps s join users u on u.id = s.owner_id \
         where s.id = $1",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;
    let Some((owner_id, owner_username)) = found else {
        return Ok(None);
    };
    if owner_id == caller.id {
        return Ok(Some(ReadAs::Owner));
    }
    if !caller.admin {
        return Ok(None);
    }
    opened(pool, caller, "sweep", id, &owner_username, now).await?;
    Ok(Some(ReadAs::Admin))
}

pub async fn owns_strategy(pool: &PgPool, caller: &Caller, id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "select exists (select 1 from strategies where id = $1 and owner_id = $2 \
         and removed_at is null)",
    )
    .bind(id)
    .bind(caller.id)
    .fetch_one(pool)
    .await
}

pub async fn owns_run(pool: &PgPool, caller: &Caller, id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("select exists (select 1 from runs where id = $1 and owner_id = $2)")
        .bind(id)
        .bind(caller.id)
        .fetch_one(pool)
        .await
}

pub async fn owns_sweep(pool: &PgPool, caller: &Caller, id: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar("select exists (select 1 from sweeps where id = $1 and owner_id = $2)")
        .bind(id)
        .bind(caller.id)
        .fetch_one(pool)
        .await
}

pub fn list_owner(caller: &Caller, requested: Option<Uuid>) -> Option<Uuid> {
    match requested {
        None => Some(caller.id),
        Some(owner) if owner == caller.id || caller.admin => Some(owner),
        Some(_) => None,
    }
}

async fn opened(
    pool: &PgPool,
    caller: &Caller,
    kind: &str,
    id: Uuid,
    owner_username: &str,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    let event = AuditEvent {
        actor_id: Some(caller.id),
        actor_username: Some(&caller.username),
        action: "admin_opened",
        target_kind: Some(kind),
        target_id: Some(id.to_string()),
        access_email: Some(&caller.access_email),
        address: caller.address.as_deref(),
        detail: Some(json!({ "owner": owner_username })),
    };
    audit::record(&mut *pool.acquire().await?, &event, now).await
}
