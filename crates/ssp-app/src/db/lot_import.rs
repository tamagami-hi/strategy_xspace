use crate::db::cost_rows::NewLot;
use serde_json::{Value, json};
use sqlx::PgConnection;

#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("the file's stock lots conflict with existing rows")]
    Conflicts(Vec<Value>),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub async fn import_lots(
    connection: &mut PgConnection,
    lots: &[NewLot<'_>],
) -> Result<(usize, usize), ImportError> {
    let mut ordered: Vec<_> = lots.iter().collect();
    ordered.sort_by_key(|lot| (lot.underlying, lot.instrument_kind, lot.first_expiry));
    let mut inserted = 0;
    let mut unchanged = 0;
    let mut conflicts = Vec::new();
    for lot in ordered {
        let id: Option<i64> = sqlx::query_scalar(
            "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, note) \
             values ($1, $2, $3, $4, $5, $6) \
             on conflict (underlying, instrument_kind, first_expiry) do nothing returning id",
        )
        .bind(lot.underlying)
        .bind(lot.instrument_kind)
        .bind(lot.lot_size)
        .bind(lot.first_expiry)
        .bind(lot.source)
        .bind(lot.note)
        .fetch_optional(&mut *connection)
        .await?;
        if id.is_some() {
            inserted += 1;
            continue;
        }
        let held: i32 = sqlx::query_scalar(
            "select lot_size from lot_sizes where underlying = $1 and instrument_kind = $2 \
             and first_expiry = $3 for update",
        )
        .bind(lot.underlying)
        .bind(lot.instrument_kind)
        .bind(lot.first_expiry)
        .fetch_one(&mut *connection)
        .await?;
        if held == lot.lot_size {
            unchanged += 1;
        } else {
            conflicts.push(json!({
                "underlying": lot.underlying,
                "instrument_kind": lot.instrument_kind,
                "first_expiry": lot.first_expiry.to_string(),
                "lot_size": held,
                "file_lot_size": lot.lot_size,
            }));
        }
    }
    if conflicts.is_empty() {
        Ok((inserted, unchanged))
    } else {
        Err(ImportError::Conflicts(conflicts))
    }
}
