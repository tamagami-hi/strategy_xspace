use crate::db::tables::TablesError;
use sqlx::PgPool;
use ssp_core::splits::{SplitKind, StockSplit};
use time::Date;

const TABLE: &str = "stock_splits";

type Columns = (i64, String, Date, i32, i32, String, bool);

pub async fn rows(pool: &PgPool) -> Result<Vec<StockSplit>, TablesError> {
    let rows: Vec<Columns> = sqlx::query_as(
        "select id, symbol, first_day, new_shares, old_shares, kind, confirmed_at is not null \
         from stock_splits where removed_at is null order by symbol, first_day",
    )
    .fetch_all(pool)
    .await?;
    rows.into_iter()
        .map(
            |(id, symbol, first_day, new_shares, old_shares, kind, confirmed)| {
                let known = SplitKind::from_name(&kind);
                Ok(StockSplit {
                    id,
                    symbol,
                    first_day,
                    new_shares,
                    old_shares,
                    kind: known.ok_or(TablesError::Unknown {
                        table: TABLE,
                        id,
                        what: "kind of split",
                        value: kind,
                    })?,
                    confirmed,
                })
            },
        )
        .collect()
}
