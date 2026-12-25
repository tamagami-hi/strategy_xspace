use super::*;
use crate::app::TestClock;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::jobs::lot_days::LotDays;
use ssp_app::jobs::lot_rises::LotRises;
use ssp_app::jobs::split_proposals::propose;
use std::path::PathBuf;
use std::sync::Arc;

type Proposed = (String, Date, i32, i32, Option<String>, String, bool);

async fn proposed(app: &TestApp) -> Vec<Proposed> {
    sqlx::query_as(
        "select symbol, first_day, new_shares, old_shares, kind, source, \
         confirmed_at is null and entered_by is null from stock_splits \
         where removed_at is null order by first_day, symbol",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

fn lots(symbol: &'static str, near: i32, far: i32) -> [NseRow<'static>; 3] {
    let (december, january) = (date!(2026 - 12 - 29), date!(2027 - 01 - 26));
    [
        ("FUTSTK", december, near),
        ("OPTSTK", december, near),
        ("FUTSTK", january, far),
    ]
    .map(|(kind, expiry, lot)| NseRow {
        kind,
        symbol,
        expiry,
        lot,
    })
}

fn store(span: &Path, day: &str, [techm, bosch, far, revised, halved]: [[i32; 2]; 5]) {
    let nifty = ["OPTIDX", "FUTIDX"].map(|kind| NseRow {
        kind,
        symbol: "NIFTY",
        expiry: date!(2026 - 12 - 29),
        lot: 65,
    });
    let rows: Vec<NseRow<'_>> = [
        lots("TECHM", techm[0], techm[1]),
        lots("BOSCHLTD", bosch[0], bosch[1]),
        lots("RELIANCE", far[0], far[1]),
        lots("INFY", revised[0], revised[1]),
        lots("ABCAPITAL", halved[0], halved[1]),
    ]
    .into_iter()
    .flatten()
    .chain(nifty)
    .collect();
    store_day(span, day, Some(&gzipped(&nse_text(&rows))));
}

fn row(symbol: &str, first_day: Date, ratio: (i32, i32), file: &str) -> Proposed {
    let (new, old) = ratio;
    (symbol.into(), first_day, new, old, None, file.into(), true)
}

#[tokio::test]
async fn a_lot_changed_on_every_living_contract_is_proposed_once_for_the_next_session() {
    let span = TempDir::new().unwrap();
    let before = [[600, 600], [25, 25], [500, 500], [700, 700], [3_100, 3_100]];
    let bonus = [
        [1_200, 1_200],
        [25, 25],
        [500, 250],
        [475, 475],
        [1_550, 1_550],
    ];
    let split = [
        [1_200, 1_200],
        [500, 500],
        [500, 250],
        [475, 475],
        [1_550, 1_550],
    ];
    store(span.path(), "2026-11-26", before);
    store(span.path(), "2026-11-27", bonus);
    store(span.path(), "2026-12-21", bonus);
    store(span.path(), "2026-12-22", split);
    let app = app_with_span(START, &fixtures(), span.path(), None).await;
    scans_seen(&app).await;
    looked_again(&app).await;
    files_read(&app, "nse", 4).await;
    looked_again(&app).await;
    let techm = "nse NSE_FO_contract_27112026.csv.gz 2026-11-27";
    let bosch = "nse NSE_FO_contract_22122026.csv.gz 2026-12-22";
    let expected = [
        row("TECHM", date!(2026 - 11 - 30), (2, 1), techm),
        row("BOSCHLTD", date!(2026 - 12 - 23), (20, 1), bosch),
    ];
    assert_eq!(proposed(&app).await, expected);
    let note: String = sqlx::query_scalar("select note from stock_splits where symbol = 'TECHM'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(
        note.contains("from 600 (file of 2026-11-26) to 1200"),
        "{note}"
    );
    assert!(note.contains("no price step was checked"), "{note}");
    assert!(!note.contains("can be as early as"), "{note}");
    let told: Vec<Value> = audited(&app, "stock_split_proposed").await;
    assert_eq!(told.len(), 2);
    assert_eq!(told[0]["symbol"], json!("TECHM"));
    let (now, rises) = (app.clock.now(), LotRises::default());
    assert_eq!(propose(&app.pool, &rises, now).await.unwrap(), 0);
    sqlx::query("update stock_splits set removed_at = now() where symbol = 'TECHM'")
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query(
        "update stock_splits set first_day = '2026-10-01', source = 'NSE' \
         where symbol = 'BOSCHLTD'",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(propose(&app.pool, &rises, now).await.unwrap(), 0);
    sqlx::query("delete from stock_splits")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(propose(&app.pool, &rises, now).await.unwrap(), 2);
    app.stop().await;
}

type Days<'a> = &'a [(&'a str, &'a str, &'a str, i32)];

async fn stored(pool: &sqlx::PgPool, rows: Days<'_>) {
    for (day, underlying, kind, lot) in rows {
        sqlx::query(
            "insert into lot_days (day, source, underlying, instrument_kind, expiry, lot_size, \
             file_name, file_sha256) values ($1::date, 'nse', $2, $3, '2026-12-29', $4, 'f', '')",
        )
        .bind(day)
        .bind(underlying)
        .bind(kind)
        .bind(lot)
        .execute(pool)
        .await
        .unwrap();
    }
}

struct Reader {
    database: crate::db::TestDatabase,
    pool: sqlx::PgPool,
    clock: Arc<TestClock>,
    watching: tokio::task::JoinHandle<()>,
}

impl Reader {
    async fn started(
        (database, pool): (crate::db::TestDatabase, sqlx::PgPool),
        catalogues: Arc<Catalogues>,
        span: Option<PathBuf>,
    ) -> Self {
        let clock = TestClock::at(START);
        let reader = Arc::new(LotDays {
            pool: pool.clone(),
            span,
            catalogues,
            sources: Sources {
                archive: fixtures(),
                candles: None,
            },
            clock: clock.clone(),
            rises: Arc::default(),
        });
        let watching = tokio::spawn(reader.watch(Wait::from_millis(10)));
        Self {
            database,
            pool,
            clock,
            watching,
        }
    }

    async fn count_until(&self, query: &'static str, wanted: i64) -> i64 {
        let deadline = tokio::time::Instant::now() + Wait::from_secs(10);
        loop {
            let found: i64 = sqlx::query_scalar(query)
                .fetch_one(&self.pool)
                .await
                .unwrap();
            if found == wanted || tokio::time::Instant::now() > deadline {
                return found;
            }
            tokio::time::sleep(Wait::from_millis(20)).await;
        }
    }

    async fn stop(self) {
        self.watching.abort();
        let _ = self.watching.await;
        self.database.drop(Some(self.pool)).await;
    }
}

const BOSCH: Days<'static> = &[
    ("2026-12-21", "BOSCHLTD", "stock_future", 25),
    ("2026-12-22", "BOSCHLTD", "stock_future", 500),
];
const PROPOSED: &str = "select count(*) from stock_splits where symbol = 'BOSCHLTD' \
    and first_day = '2026-12-23'";

#[tokio::test]
async fn a_start_after_every_file_was_read_still_proposes_from_the_stored_days() {
    let (database, pool) = crate::db::TestDatabase::migrated().await;
    stored(&pool, BOSCH).await;
    let reader = Reader::started((database, pool), Arc::default(), None).await;
    assert_eq!(reader.count_until(PROPOSED, 1).await, 1);
    reader.stop().await;
}

#[tokio::test]
async fn a_folder_that_cannot_be_read_does_not_stop_the_proposals() {
    let (database, pool) = crate::db::TestDatabase::migrated().await;
    stored(&pool, BOSCH).await;
    let span = TempDir::new().unwrap();
    std::fs::write(span.path().join("nse"), b"not a folder").unwrap();
    let folder = Some(span.path().to_path_buf());
    let reader = Reader::started((database, pool), Arc::default(), folder).await;
    assert_eq!(reader.count_until(PROPOSED, 1).await, 1);
    reader.stop().await;
}

#[tokio::test]
async fn a_failure_to_propose_does_not_plan_the_lots_again_at_every_look() {
    let (database, pool) = crate::db::TestDatabase::migrated().await;
    let data = TempDir::new().unwrap();
    crate::market_scan::scan(&pool, &fixtures(), None, data.path()).await;
    let sources = Sources {
        archive: fixtures(),
        candles: None,
    };
    let catalogues = Arc::new(Catalogues::default());
    catalogues.rebuild(&pool, &sources, START).await.unwrap();
    assert!(held_underlyings(&catalogues).unwrap().contains("NIFTY"));
    stored(&pool, &[("2026-10-27", "NIFTY", "index_option", 1_234)]).await;
    stored(&pool, BOSCH).await;
    sqlx::query("alter table stock_splits rename to elsewhere")
        .execute(&pool)
        .await
        .unwrap();
    let reader = Reader::started((database, pool), catalogues, None).await;
    let planned = "select count(*) from lot_sizes where lot_size = 1234";
    assert_eq!(reader.count_until(planned, 1).await, 1);
    sqlx::query("delete from lot_sizes where lot_size = 1234")
        .execute(&reader.pool)
        .await
        .unwrap();
    for _ in 0..5 {
        reader.clock.advance(Duration::minutes(2));
        tokio::time::sleep(Wait::from_millis(100)).await;
    }
    assert_eq!(reader.count_until(planned, 0).await, 0);
    reader.stop().await;
}

#[tokio::test]
async fn a_gap_in_the_files_is_named_with_the_earliest_day_it_leaves_possible() {
    let (database, pool) = crate::db::TestDatabase::migrated().await;
    let days = [
        ("2026-11-26", "TECHM", "stock_future", 600),
        ("2026-11-30", "TECHM", "stock_future", 1_200),
    ];
    stored(&pool, &days).await;
    assert_eq!(
        propose(&pool, &LotRises::default(), START).await.unwrap(),
        1
    );
    let (first_day, note): (Date, String) =
        sqlx::query_as("select first_day, note from stock_splits")
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(first_day, date!(2026 - 12 - 01));
    let gap = "No file between 2026-11-26 and 2026-11-30 was read, so the first day can be as \
        early as 2026-11-30.";
    assert!(note.contains(gap), "{note}");
    database.drop(Some(pool)).await;
}
