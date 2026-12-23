use crate::db::TestDatabase;
use sqlx::{AssertSqlSafe, PgPool};

async fn code_of(pool: &PgPool, statement: &str) -> Option<String> {
    match sqlx::query(AssertSqlSafe(statement.to_string()))
        .execute(pool)
        .await
    {
        Ok(_) => None,
        Err(error) => error
            .as_database_error()
            .and_then(|error| error.code())
            .map(|code| code.into_owned()),
    }
}

const ACCEPTED: &str = "insert into source_days (date, source, kind, state, scanned_at) \
                        values ('2026-10-29', 'INDICES/NIFTY', 'archive_chain', 'accepted', now())";

#[tokio::test]
async fn the_table_refuses_a_second_row_a_reason_on_an_accepted_day_and_a_chain_s_holdings() {
    let (database, pool) = TestDatabase::migrated().await;
    assert_eq!(code_of(&pool, ACCEPTED).await, None);
    assert_eq!(code_of(&pool, ACCEPTED).await.as_deref(), Some("23505"));
    let with_reason = "insert into source_days (date, source, kind, state, reason, scanned_at) \
                       values ('2026-10-30', 'INDICES/NIFTY', 'archive_chain', 'accepted', \
                       'unclassified', now())";
    assert_eq!(code_of(&pool, with_reason).await.as_deref(), Some("23514"));
    let refused_bare = "insert into source_days (date, source, kind, state, scanned_at) \
                        values ('2026-10-30', 'INDICES/NIFTY', 'archive_chain', 'refused', now())";
    assert_eq!(code_of(&pool, refused_bare).await.as_deref(), Some("23514"));
    let chain_holdings = "insert into source_days (date, source, kind, state, scanned_at, \
                          holdings) values ('2026-10-30', 'INDICES/NIFTY', 'archive_chain', \
                          'accepted', now(), '[]')";
    assert_eq!(
        code_of(&pool, chain_holdings).await.as_deref(),
        Some("23514")
    );
    let matrix_holdings = "insert into source_days (date, source, kind, state, scanned_at, \
                           holdings) values ('2026-10-30', 'STOCKS', 'archive_matrix', \
                           'accepted', now(), '[]')";
    assert_eq!(code_of(&pool, matrix_holdings).await, None);
    let no_frames = "insert into source_days (date, source, kind, state, frames, scanned_at) \
                     values ('2026-10-31', 'STOCKS', 'archive_matrix', 'accepted', -1, now())";
    assert_eq!(code_of(&pool, no_frames).await.as_deref(), Some("23514"));
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_market_scan_job_row_is_accepted() {
    let (database, pool) = TestDatabase::migrated().await;
    let job = "insert into jobs (id, kind, target, status, created_at) \
               values (gen_random_uuid(), 'market_scan', '{}', 'queued', now())";
    assert_eq!(code_of(&pool, job).await, None);
    database.drop(Some(pool)).await;
}

fn holding(key: &str, kite_token: Option<u64>) -> ssp_core::scan::Holding {
    ssp_core::scan::Holding {
        key: ssp_core::instrument::InstrumentKey::parse(key).unwrap(),
        kite_token,
        lot: Some(500),
    }
}

async fn seed_stocks(pool: &PgPool, records: &[(time::Date, Vec<ssp_core::scan::Holding>)]) {
    use ssp_core::scan::{ScanKind, ScanRecord, ScanState};
    for (date, holdings) in records {
        let (kind, state) = (ScanKind::ArchiveMatrix, ScanState::Accepted);
        let record = ScanRecord {
            holdings: Some(holdings.clone()),
            ..ScanRecord::unread(*date, "STOCKS".to_string(), kind, state)
        };
        ssp_app::db::source_days::put(pool, &record, time::OffsetDateTime::UNIX_EPOCH)
            .await
            .unwrap();
    }
}

#[tokio::test]
async fn spans_give_each_held_key_its_first_and_last_day_and_holding_the_asked_or_latest_record() {
    use ssp_app::db::holdings::{held_on, holding as held, spans};
    use time::macros::date;
    let (database, pool) = TestDatabase::migrated().await;
    let (stock, future) = ("EQ:NSE:RELIANCE", "SFUT:NFO:RELIANCE:2026-11-27");
    seed_stocks(
        &pool,
        &[
            (date!(2026 - 10 - 28), vec![holding(stock, Some(1))]),
            (
                date!(2026 - 10 - 29),
                vec![holding(stock, Some(2)), holding(future, Some(9))],
            ),
            (date!(2026 - 10 - 30), vec![holding(stock, Some(3))]),
        ],
    )
    .await;
    let parse = |text| ssp_core::instrument::InstrumentKey::parse(text).unwrap();
    let absent = parse("EQ:NSE:TCS");
    let found = spans(&pool, &[parse(stock), parse(future), absent])
        .await
        .unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!(
        found[&parse(stock)],
        (date!(2026 - 10 - 28), date!(2026 - 10 - 30))
    );
    assert_eq!(
        found[&parse(future)],
        (date!(2026 - 10 - 29), date!(2026 - 10 - 29))
    );
    let on = held(&pool, &parse(stock), Some(date!(2026 - 10 - 29)))
        .await
        .unwrap();
    assert_eq!(
        on.map(|(day, one)| (day, one.kite_token)),
        Some((date!(2026 - 10 - 29), Some(2)))
    );
    let latest = held(&pool, &parse(stock), None).await.unwrap();
    assert_eq!(
        latest.map(|(day, one)| (day, one.kite_token)),
        Some((date!(2026 - 10 - 30), Some(3)))
    );
    assert_eq!(held(&pool, &absent, None).await.unwrap(), None);
    let named = held_on(&pool, date!(2026 - 10 - 29), "RELIANCE")
        .await
        .unwrap();
    assert_eq!(named.len(), 2);
    assert!(
        held_on(&pool, date!(2026 - 10 - 29), "RELIANC")
            .await
            .unwrap()
            .is_empty()
    );
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn equity_records_folded_after_a_scan_s_time_hold_only_later_scans() {
    use crate::market_candle_days::candle_root;
    use ssp_app::db::source_days::{EquityRecord, fold_equity, put};
    use ssp_core::scan::candles::equity_record;
    use time::macros::{date, datetime};
    let (database, pool) = TestDatabase::migrated().await;
    let folded = |after| {
        let pool = pool.clone();
        async move {
            let mut held: Vec<EquityRecord> = Vec::new();
            fold_equity(&pool, after, |record| held.push(record))
                .await
                .unwrap();
            held
        }
    };
    let scanned = datetime!(2026-12-16 19:45:31 UTC);
    for date in [date!(2024 - 03 - 27), date!(2024 - 03 - 28)] {
        let record = equity_record(&candle_root(), date);
        put(&pool, &record, scanned).await.unwrap();
    }
    let first = folded(None).await;
    assert_eq!(first.len(), 2);
    let dates: Vec<_> = first.iter().map(|(date, _, _)| *date).collect();
    assert_eq!(dates, vec![date!(2024 - 03 - 27), date!(2024 - 03 - 28)]);
    let newest = first.iter().map(|(_, _, at)| *at).max();
    assert_eq!(newest, Some(scanned));
    let again = folded(newest).await;
    assert!(
        again.is_empty(),
        "the scan read before is read again: {again:?}"
    );
    let later = scanned + time::Duration::seconds(1);
    let record = equity_record(&candle_root(), date!(2024 - 03 - 28));
    put(&pool, &record, later).await.unwrap();
    let next = folded(newest).await;
    assert_eq!(next.len(), 1, "{next:?}");
    assert_eq!(next[0].2, later);
    database.drop(Some(pool)).await;
}
