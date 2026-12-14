use crate::db::audit::AuditEvent;
use crate::db::lot_days;
use crate::db::settings;
use crate::db::tables::{self, TablesError};
use crate::jobs::lot_plan::{Change, Plan, planned};
use serde_json::{Value, json};
use sqlx::PgConnection;
use ssp_core::tables::{InstrumentKind, LotSizeRow};
use std::collections::BTreeSet;
use time::OffsetDateTime;

pub const NOTE: &str = "kept current from each day's lots, Dhan's before NSE's (SIM-8)";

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

pub async fn lock(connection: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query("lock table lot_sizes in share row exclusive mode")
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn locked_rows(connection: &mut PgConnection) -> Result<Vec<LotSizeRow>, TablesError> {
    lock(connection).await?;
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
    source_of: impl Fn(&Change) -> String,
    now: OffsetDateTime,
) -> sqlx::Result<Value> {
    for change in &plan.changes {
        add(connection, change, &source_of(change), now).await?;
    }
    let is_add = |change: &&Change| matches!(change, Change::Add { .. });
    let added = plan.changes.iter().filter(is_add).count();
    Ok(json!({
        "added": added,
        "corrected": plan.changes.len() - added,
        "unchanged": plan.unchanged,
    }))
}

pub async fn keep_current(
    connection: &mut PgConnection,
    held: &BTreeSet<String>,
    now: OffsetDateTime,
) -> Result<Value, TablesError> {
    let rows = locked_rows(connection).await?;
    let Some(mut standing) = lot_days::standing(connection, held).await? else {
        return Ok(json!({ "added": 0, "corrected": 0, "unchanged": 0 }));
    };
    if !settings::stock_option_rows_seeded(&mut *connection).await? {
        let contracts = &mut standing.master.contracts;
        contracts.retain(|contract, _| contract.kind != InstrumentKind::StockOption);
    }
    let plan = planned(&rows, &standing.master, standing.day);
    let source_of = |change: &Change| standing.source_of(change, &rows);
    Ok(apply(connection, &plan, source_of, now).await?)
}
