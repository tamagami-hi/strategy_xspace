use crate::db::TestDatabase;
use ssp_app::db::lot_days::{self, LotFile, LotRow, LotSource};
use ssp_app::db::lot_refresh::keep_current;
use ssp_app::db::tables;
use ssp_core::tables::{InstrumentKind, lot_size_in_force};
use std::collections::BTreeSet;
use time::Date;
use time::macros::{date, datetime};

const DAY: Date = date!(2026 - 10 - 30);
const NOVEMBER_24: Date = date!(2026 - 11 - 24);
const NSE_FILE: &str = "NSE_FO_contract_30102026.csv.gz";
const DHAN_FILE: &str = "api-scrip-master-detailed.csv";

const PREVIOUS_STANDING: &str = "select distinct on (underlying, instrument_kind, expiry) \
    underlying, instrument_kind, expiry, lot_size, source, file_name, day from lot_days \
    where expiry is not null and underlying = any($1) \
    order by underlying, instrument_kind, expiry, source = 'nse' desc, day desc";

type Stood = (String, String, Option<Date>, i32, String, String, Date);

fn nifty_option(lot: i32) -> LotRow {
    LotRow {
        underlying: "NIFTY".to_string(),
        kind: InstrumentKind::IndexOption,
        expiry: Some(NOVEMBER_24),
        lot,
    }
}

fn file(source: LotSource, name: &'static str) -> LotFile<'static> {
    LotFile {
        source,
        day: DAY,
        name,
        sha256: Some("ab"),
    }
}

#[tokio::test]
async fn lots_the_previous_release_kept_nse_first_are_planned_again_dhan_first() {
    let (database, pool) = TestDatabase::migrated().await;
    let at = datetime!(2026-10-30 18:00 +05:30);
    let held = BTreeSet::from(["NIFTY".to_string()]);
    let mut transaction = pool.begin().await.unwrap();
    let nse = file(LotSource::Nse, NSE_FILE);
    lot_days::record(&mut transaction, &nse, &[nifty_option(75)], at)
        .await
        .unwrap();
    let dhan = file(LotSource::Dhan, DHAN_FILE);
    lot_days::record(&mut transaction, &dhan, &[nifty_option(65)], at)
        .await
        .unwrap();
    sqlx::query(
        "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, \
         verified, verified_at, note) values ('NIFTY', 'index_option', 75, $1, $2, true, $3, \
         'kept current from each day''s lots, NSE''s before Dhan''s (SIM-8)')",
    )
    .bind(NOVEMBER_24)
    .bind(format!("nse {NSE_FILE} {DAY}"))
    .bind(at)
    .execute(&mut *transaction)
    .await
    .unwrap();
    let summary = keep_current(&mut transaction, &held, at).await.unwrap();
    transaction.commit().await.unwrap();
    assert_eq!(summary["corrected"], 1, "{summary}");
    let rows = tables::lot_sizes(&pool).await.unwrap();
    let kind = InstrumentKind::IndexOption;
    let in_force = lot_size_in_force(&rows, "NIFTY", kind, NOVEMBER_24).unwrap();
    assert_eq!(in_force.lot_size, 65);
    let source: String = sqlx::query_scalar("select source from lot_sizes where id = $1")
        .bind(in_force.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(source, format!("dhan {DHAN_FILE} {DAY}"));
    let previous: Vec<Stood> = sqlx::query_as(PREVIOUS_STANDING)
        .bind(vec!["NIFTY"])
        .fetch_all(&pool)
        .await
        .unwrap();
    let nse_row = (
        "NIFTY".to_string(),
        "index_option".to_string(),
        Some(NOVEMBER_24),
        75,
        "nse".to_string(),
        NSE_FILE.to_string(),
        DAY,
    );
    assert_eq!(
        previous,
        [nse_row],
        "the previous release reads the rows as it wrote them"
    );
    database.drop(Some(pool)).await;
}
