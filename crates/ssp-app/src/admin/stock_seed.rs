use crate::admin::console::{block_on, connect, finish};
use crate::db::audit::{self, AuditEvent};
use crate::db::lot_refresh::lock;
use crate::db::settings::{self, NSE_LOTS_REREAD, STOCK_OPTION_ROWS};
use serde_json::json;
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;

const ROWS: &str = include_str!("stock_option_rows.sql");
const FUTURE_DELIVERY_ROWS: &str = include_str!("stock_future_rows.sql");

async fn set_true(
    connection: &mut PgConnection,
    key: &str,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into settings (key, value, updated_at) values ($1, 'true'::jsonb, $2) \
         on conflict (key) do update set value = excluded.value, updated_by = null, \
         updated_at = excluded.updated_at",
    )
    .bind(key)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn seed(pool: &PgPool, now: OffsetDateTime) -> sqlx::Result<Option<u64>> {
    let mut transaction = pool.begin().await?;
    lock(&mut transaction).await?;
    if settings::stock_option_rows_seeded(&mut *transaction).await? {
        return Ok(None);
    }
    sqlx::raw_sql(ROWS).execute(&mut *transaction).await?;
    let entered: i64 = sqlx::query_scalar(
        "select count(*) from charge_rates where instrument_kind = 'stock_option'",
    )
    .fetch_one(&mut *transaction)
    .await?;
    let deliveries = sqlx::raw_sql(FUTURE_DELIVERY_ROWS)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
    for key in [STOCK_OPTION_ROWS, NSE_LOTS_REREAD] {
        set_true(&mut transaction, key, now).await?;
    }
    let detail = json!({ "charge_rates": entered, "stock_future_delivery": deliveries });
    let event = AuditEvent {
        action: "stock_option_rows_seeded",
        target_kind: Some("charge_rates"),
        detail: Some(detail),
        ..AuditEvent::default()
    };
    audit::record(&mut transaction, &event, now).await?;
    transaction.commit().await?;
    Ok(Some(entered.unsigned_abs()))
}

pub fn run_seed_stock_options() -> u8 {
    finish(block_on(async {
        let pool = connect().await?;
        let seeded = seed(&pool, OffsetDateTime::now_utc()).await?;
        Ok(match seeded {
            Some(rows) => format!(
                "{rows} stock_option charge rows and a stock future's delivery rows entered and {STOCK_OPTION_ROWS} set: the lot jobs keep stock option lots from their next look, and read every stored NSE contract file once more for the lots it lacks"
            ),
            None => format!("{STOCK_OPTION_ROWS} is already set: nothing was entered"),
        })
    }))
}
