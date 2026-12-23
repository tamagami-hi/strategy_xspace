use crate::archive::fixtures;
use crate::db::TestDatabase;
use sqlx::PgPool;
use ssp_app::db::holdings::spans;
use ssp_app::db::source_days::put;
use ssp_core::archive::layout::{MatrixKind, list_matrix_days};
use ssp_core::feed::instruments::Spans;
use ssp_core::instrument::InstrumentKey;
use ssp_core::scan::archive::scan_matrix;
use std::collections::BTreeSet;
use std::time::{Duration, Instant};
use time::macros::date;
use time::{Date, OffsetDateTime};

const EACH_KEY_AGAINST_EACH_DAY: &str = "select asked.key, min(days.date), max(days.date) \
     from unnest($1::text[]) as asked(key) join source_days days \
     on days.holdings @> jsonb_build_array(jsonb_build_object('key', asked.key)) \
     where days.kind = 'archive_matrix' and days.state = 'accepted' group by asked.key";
const MATRICES: [&str; 5] = [
    "matrix",
    "examples/matrix-runs/example-b",
    "examples/matrix-runs/zero",
    "examples/matrix-runs/mixed",
    "examples/matrix-runs/slot",
];
const DAYS_BETWEEN_MATRICES: usize = 30;
const STOCKS: i32 = 200;
const MOST_TIMES_ONE_KEY: u32 = 25;

async fn scanned(pool: &PgPool) -> BTreeSet<InstrumentKey> {
    let mut held = BTreeSet::new();
    for (matrix, later) in MATRICES
        .into_iter()
        .zip((0..).step_by(DAYS_BETWEEN_MATRICES))
    {
        let root = fixtures().join("..").join(matrix);
        for kind in MatrixKind::ALL {
            let Ok(listing) = list_matrix_days(&root, kind) else {
                continue;
            };
            for files in &listing.days {
                let mut record = scan_matrix(files);
                record.date += time::Duration::days(later);
                put(pool, &record, OffsetDateTime::UNIX_EPOCH)
                    .await
                    .unwrap();
                let holdings = record.holdings.iter().flatten();
                held.extend(holdings.map(|holding| holding.key));
            }
        }
    }
    held
}

async fn as_before(pool: &PgPool, keys: &[InstrumentKey]) -> Spans {
    let texts: Vec<String> = keys.iter().map(ToString::to_string).collect();
    let rows: Vec<(String, Date, Date)> = sqlx::query_as(EACH_KEY_AGAINST_EACH_DAY)
        .bind(&texts)
        .fetch_all(pool)
        .await
        .unwrap();
    let spanned = |(key, first, last): (String, Date, Date)| {
        (InstrumentKey::parse(&key).unwrap(), (first, last))
    };
    rows.into_iter().map(spanned).collect()
}

#[tokio::test]
async fn the_spans_of_every_key_the_fixtures_hold_are_those_of_testing_each_key_on_each_day() {
    let (database, pool) = TestDatabase::migrated().await;
    let mut keys: Vec<InstrumentKey> = scanned(&pool).await.into_iter().collect();
    assert!(keys.len() > 20, "{}", keys.len());
    keys.push(InstrumentKey::parse("EQ:NSE:NEVERHELD").unwrap());
    let first = keys[0];
    keys.push(first);
    for (date, kind, state, reason) in [
        ("2020-01-01", "archive_matrix", "refused", Some("torn")),
        ("2020-01-02", "candle", "accepted", None),
    ] {
        sqlx::query(
            "insert into source_days (date, source, kind, state, reason, scanned_at, holdings) \
             values ($1::text::date, 'STOCKS', $2, $3, $4, now(), $5)",
        )
        .bind(date)
        .bind(kind)
        .bind(state)
        .bind(reason)
        .bind(serde_json::json!([{"key": first.to_string(), "lot": 1, "kite_token": null}]))
        .execute(&pool)
        .await
        .unwrap();
    }
    let found = spans(&pool, &keys).await.unwrap();
    assert_eq!(found, as_before(&pool, &keys).await);
    assert_eq!(found.len(), keys.len() - 2);
    assert!(found[&first].0 > date!(2020 - 01 - 02));
    assert!(spans(&pool, &[]).await.unwrap().is_empty());
    database.drop(Some(pool)).await;
}

async fn quickest(pool: &PgPool, keys: &[InstrumentKey]) -> Duration {
    let mut quickest = Duration::MAX;
    for _ in 0..3 {
        let started = Instant::now();
        assert_eq!(spans(pool, keys).await.unwrap().len(), keys.len());
        quickest = quickest.min(started.elapsed());
    }
    quickest
}

#[tokio::test]
async fn the_spans_of_two_hundred_keys_take_about_as_long_as_one_s() {
    let (database, pool) = TestDatabase::migrated().await;
    sqlx::query(
        "insert into source_days (date, source, kind, state, scanned_at, holdings) \
         select date '2026-01-01' + day, 'STOCKS', 'archive_matrix', 'accepted', now(), \
         (select jsonb_agg(jsonb_build_object('key', 'EQ:NSE:STOCK' || stock, 'lot', 500, \
         'kite_token', (100000 + stock)::text)) from generate_series(1, 900) stock) \
         from generate_series(1, 100) day",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query("analyze source_days")
        .execute(&pool)
        .await
        .unwrap();
    let keys: Vec<InstrumentKey> = (1..=STOCKS)
        .map(|stock| InstrumentKey::parse(&format!("EQ:NSE:STOCK{stock}")).unwrap())
        .collect();
    let one = quickest(&pool, &keys[..1]).await;
    let all = quickest(&pool, &keys).await;
    assert!(
        all < one * MOST_TIMES_ONE_KEY,
        "one key took {one:?} and {STOCKS} took {all:?}"
    );
    database.drop(Some(pool)).await;
}
