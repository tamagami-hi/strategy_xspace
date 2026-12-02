use crate::db::audit::{self, AuditEvent};
use crate::db::caller::Caller;
use crate::db::notifications::{self, Notice, Party};
use serde_json::json;
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

pub const RUN_SHARED: &str = "run_shared";
pub const STRATEGY_COPIED: &str = "strategy_copied";
pub const SHARE_STOPPED: &str = "share_stopped";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Subject<'a> {
    pub kind: &'a str,
    pub id: Uuid,
    pub name: &'a str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Target<'a> {
    pub kind: &'a str,
    pub id: Uuid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShareEvent<'a> {
    pub kind: &'a str,
    pub owner: Party<'a>,
    pub receiver: Party<'a>,
    pub subject: Subject<'a>,
    pub target: Target<'a>,
    pub copied_version: Option<i32>,
}

pub fn actor(caller: &Caller) -> Party<'_> {
    Party {
        id: caller.id,
        username: &caller.username,
    }
}

pub async fn record(
    connection: &mut PgConnection,
    caller: &Caller,
    event: &ShareEvent<'_>,
    at: OffsetDateTime,
) -> sqlx::Result<()> {
    let notice = Notice {
        kind: event.kind,
        actor: actor(caller),
        owner: event.owner,
        receiver: event.receiver,
        subject_kind: event.subject.kind,
        subject_id: event.subject.id,
        subject_name: event.subject.name,
    };
    notifications::tell_all_but_the_actor(connection, &notice, at).await?;
    let mut detail = json!({
        "owner": event.owner.username,
        "receiver": event.receiver.username,
    });
    if let Some(version) = event.copied_version {
        detail["copy_id"] = json!(event.subject.id);
        detail["version"] = json!(version);
    }
    let audited = AuditEvent {
        actor_id: Some(caller.id),
        actor_username: Some(&caller.username),
        action: event.kind,
        target_kind: Some(event.target.kind),
        target_id: Some(event.target.id.to_string()),
        access_email: Some(&caller.access_email),
        address: caller.address.as_deref(),
        detail: Some(detail),
    };
    audit::record(connection, &audited, at).await
}
