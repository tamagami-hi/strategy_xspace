use crate::db::audit::{self, AuditEvent};
use crate::db::mcp_clients::McpClientRow;
use crate::db::mcp_refusals::{self, REFUSED, Target, Told};
use serde_json::json;
use sqlx::PgPool;
use std::collections::HashMap;
use time::{Duration, OffsetDateTime};
use tokio::sync::Mutex;

const EACH: Duration = Duration::HOUR;
const MOST_UNKNOWN: usize = 100;
const CONNECTION: &str = "mcp_client";
const OTHERS: &str = "mcp_clients";
const MORE: &str = "mcp_others";

pub enum Caller<'a> {
    Connection(&'a McpClientRow),
    ClientId(&'a str),
    Address(Option<&'a str>),
}

impl Caller<'_> {
    fn target(&self) -> Target {
        let named = |kind: &str, id: String| (kind.to_string(), Some(id));
        match self {
            Self::Connection(row) => named(CONNECTION, row.id.to_string()),
            Self::ClientId(id) => named("client_id", (*id).to_string()),
            Self::Address(address) => named("address", address.unwrap_or("unknown").to_string()),
        }
    }
}

#[derive(Default)]
pub struct Refusals {
    told: Mutex<Option<HashMap<Told, OffsetDateTime>>>,
}

impl Refusals {
    pub async fn record(
        &self,
        pool: &PgPool,
        caller: &Caller<'_>,
        reason: &str,
        address: Option<&str>,
        now: OffsetDateTime,
    ) -> sqlx::Result<()> {
        let mut held = self.told.lock().await;
        let mut told = match held.take() {
            Some(told) => told,
            None => mcp_refusals::since(pool, now - EACH).await?,
        };
        told.retain(|_, at| now - *at < EACH);
        let written = tell(pool, &told, caller, reason, address, now).await;
        if let Ok(Some(key)) = &written {
            told.insert(key.clone(), now);
        }
        *held = Some(told);
        written.map(|_| ())
    }
}

async fn tell(
    pool: &PgPool,
    told: &HashMap<Told, OffsetDateTime>,
    caller: &Caller<'_>,
    reason: &str,
    address: Option<&str>,
    now: OffsetDateTime,
) -> sqlx::Result<Option<Told>> {
    let known = match caller {
        Caller::Connection(row) => Some(*row),
        _ => None,
    };
    let unknown = told.keys().filter(|((kind, _), _)| kind != CONNECTION);
    let is_full = known.is_none() && unknown.count() >= MOST_UNKNOWN;
    let asked = (caller.target(), reason.to_string());
    let key = match is_full && !told.contains_key(&asked) {
        true => ((OTHERS.to_string(), None), MORE.to_string()),
        false => asked,
    };
    if told.contains_key(&key) {
        return Ok(None);
    }
    let ((kind, id), reason) = &key;
    let mut detail = json!({ "reason": reason });
    if let Some(row) = known {
        detail["client_id"] = json!(row.client_id);
    }
    let email = known.map(|row| format!("mcp:{}", row.name));
    let event = AuditEvent {
        action: REFUSED,
        target_kind: Some(kind),
        target_id: id.clone(),
        access_email: email.as_deref(),
        address,
        detail: Some(detail),
        ..AuditEvent::default()
    };
    let mut connection = pool.acquire().await?;
    audit::record(&mut connection, &event, now).await?;
    Ok(Some(key))
}
