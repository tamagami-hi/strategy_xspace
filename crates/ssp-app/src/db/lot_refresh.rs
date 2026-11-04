use crate::db::audit::{self, AuditEvent};
use crate::db::tables::{self, TablesError};
use crate::jobs::lot_plan::{Change, Plan};
use crate::jobs::queue::Kind;
use serde_json::{Value, json};
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection, PgPool};
use ssp_core::tables::LotSizeRow;
use time::{Date, OffsetDateTime};

pub const NOTE: &str = "refreshed from the broker's public instrument master (SIM-8)";

#[derive(Debug, FromRow)]
pub struct LastRefresh {
    pub status: String,
    pub error: Option<String>,
    pub finished_at: OffsetDateTime,
    pub summary: Option<Json<Value>>,
}

pub fn system_event(action: &str, detail: Value) -> AuditEvent<'_> {
    AuditEvent {
        actor_id: None,
        actor_username: None,
        action,
        target_kind: Some("lot_sizes"),
        target_id: None,
        access_email: None,
        address: None,
        detail: Some(detail),
    }
}

pub async fn locked_rows(connection: &mut PgConnection) -> Result<Vec<LotSizeRow>, TablesError> {
    sqlx::query("lock table lot_sizes in share row exclusive mode")
        .execute(&mut *connection)
        .await?;
    tables::lot_sizes(connection).await
}

async fn add(
    connection: &mut PgConnection,
    change: &Change,
    source: &str,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    match change {
        Change::Add {
            underlying,
            kind,
            lot_size,
            first_expiry,
        } => {
            sqlx::query(
                "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, \
                 source, verified, verified_at, note) values ($1, $2, $3, $4, $5, true, $6, $7)",
            )
            .bind(underlying)
            .bind(kind.name())
            .bind(lot_size)
            .bind(first_expiry)
            .bind(source)
            .bind(now)
            .bind(NOTE)
            .execute(connection)
            .await?;
        }
        Change::Correct { id, lot_size, .. } => {
            sqlx::query(
                "update lot_sizes set lot_size = $2, source = $3, verified = true, \
                 verified_by = null, verified_at = $4, note = $5 where id = $1",
            )
            .bind(id)
            .bind(lot_size)
            .bind(source)
            .bind(now)
            .bind(NOTE)
            .execute(connection)
            .await?;
        }
    }
    Ok(())
}

pub async fn apply(
    connection: &mut PgConnection,
    plan: &Plan,
    source: &str,
    file_date: Date,
    now: OffsetDateTime,
) -> sqlx::Result<Value> {
    for change in &plan.changes {
        add(connection, change, source, now).await?;
    }
    let is_add = |change: &&Change| matches!(change, Change::Add { .. });
    let added = plan.changes.iter().filter(is_add).count();
    let summary = json!({
        "file_date": file_date.to_string(),
        "added": added,
        "corrected": plan.changes.len() - added,
        "unchanged": plan.unchanged,
    });
    let event = system_event("lot_refresh", summary.clone());
    audit::record(connection, &event, now).await?;
    Ok(summary)
}

pub async fn last(pool: &PgPool) -> sqlx::Result<Option<LastRefresh>> {
    sqlx::query_as(
        "select status, error, finished_at, progress as summary from jobs \
         where kind = $1 and finished_at is not null order by finished_at desc, id desc limit 1",
    )
    .bind(Kind::LotRefresh.name())
    .fetch_optional(pool)
    .await
}
