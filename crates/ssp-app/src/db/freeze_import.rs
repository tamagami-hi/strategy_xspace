use crate::jobs::nse_freeze::{FreezeKey, NseFreezes};
use serde_json::{Value, json};
use sqlx::PgConnection;
use time::{Date, OffsetDateTime};

pub const IMPORTED: &str = "nse ";
pub const NOTE: &str = "MaxTradQty less one: NSE circular 53/2021 freezes an order above the \
    freeze quantity";

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Imported {
    pub added: u64,
    pub hand_rows_stand: Vec<FreezeKey>,
}

impl Imported {
    pub fn view(&self, freezes: &NseFreezes) -> Value {
        let hand: Vec<Value> = self
            .hand_rows_stand
            .iter()
            .map(|key| json!({ "underlying": key.underlying, "instrument_kind": key.kind.name() }))
            .collect();
        json!({
            "added": self.added,
            "hand_rows_stand": hand,
            "unknown": freezes.unknown_view(),
        })
    }
}

async fn in_force(
    connection: &mut PgConnection,
    key: &FreezeKey,
    day: Date,
) -> sqlx::Result<Option<i64>> {
    sqlx::query_scalar(
        "select freeze_qty from freeze_quantities where underlying = $1 \
         and instrument_kind = $2 and effective_from <= $3 order by effective_from desc limit 1",
    )
    .bind(&key.underlying)
    .bind(key.kind.name())
    .bind(day)
    .fetch_optional(connection)
    .await
}

pub async fn import(
    connection: &mut PgConnection,
    day: Date,
    source: &str,
    freezes: &NseFreezes,
    now: OffsetDateTime,
) -> sqlx::Result<Imported> {
    let mut imported = Imported::default();
    for (key, quantity) in &freezes.quantities {
        if in_force(connection, key, day).await? == Some(*quantity) {
            continue;
        }
        let written = sqlx::query(
            "insert into freeze_quantities (underlying, instrument_kind, freeze_qty, \
             effective_from, source, verified, verified_at, note) \
             values ($1, $2, $3, $4, $5, true, $6, $7) \
             on conflict (underlying, instrument_kind, effective_from) do update set \
             freeze_qty = excluded.freeze_qty, source = excluded.source, verified = true, \
             verified_by = null, verified_at = excluded.verified_at, note = excluded.note \
             where freeze_quantities.source like $8",
        )
        .bind(&key.underlying)
        .bind(key.kind.name())
        .bind(quantity)
        .bind(day)
        .bind(source)
        .bind(now)
        .bind(NOTE)
        .bind(format!("{IMPORTED}%"))
        .execute(&mut *connection)
        .await?;
        match written.rows_affected() {
            0 => imported.hand_rows_stand.push(key.clone()),
            added => imported.added += added,
        }
    }
    Ok(imported)
}
