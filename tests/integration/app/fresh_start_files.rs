use crate::app::TestApp;
use crate::db::TestDatabase;
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};
use ssp_app::admin::fresh_start::{FreshStart, FreshStartError, fresh_start};
use ssp_core::results::daily::{DailyRow, DayStatus};
use ssp_core::results::restamp::{schema_of, stamped};
use ssp_core::results::table::{read_table, write_table};
use ssp_core::results::view::ViewDay;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;
use time::OffsetDateTime;
use time::macros::{date, datetime};
use uuid::Uuid;

const NOW: OffsetDateTime = datetime!(2026-12-16 18:00 UTC);
const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");
const LOCK: &str = "hashtext('ssp_app_serving')";

fn series() -> Vec<ViewDay> {
    [date!(2026 - 10 - 27), date!(2026 - 10 - 28)]
        .into_iter()
        .map(|day| ViewDay {
            day: DailyRow::left_out(day, DayStatus::NoData, Some(2)),
            kept: true,
            removed_by: None,
            pct_slippage: Some(5),
        })
        .collect()
}

fn write_series(path: &Path, schema: u32) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    write_table(path, &series()).unwrap();
    stamped(path, schema).unwrap();
}

fn touch(path: &Path) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, "kept by the test").unwrap();
}

async fn owner(pool: &PgPool) -> (Uuid, Uuid) {
    let (owner, strategy) = (Uuid::now_v7(), Uuid::now_v7());
    sqlx::query(
        "insert into users (id, username, email, role, password_hash, must_change_password, active)
         values ($1, 'owner', 'owner@strategyspace.test', 'user', 'argon2id-hash', false, true)",
    )
    .bind(owner)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into strategies (id, owner_id, name, latest_version, archived)
         values ($1, $2, 'straddle', 1, false)",
    )
    .bind(strategy)
    .bind(owner)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into strategy_versions (strategy_id, version, owner_id, created_by, spec, schema_version)
         values ($1, 1, $2, $2, '{\"legs\": []}', 1)",
    )
    .bind(strategy)
    .bind(owner)
    .execute(pool)
    .await
    .unwrap();
    (owner, strategy)
}

async fn trial(pool: &PgPool, (owner, strategy): (Uuid, Uuid), daily_path: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into trial_ledger (id, owner_id, strategy_id, from_date, to_date, data_mode, source, daily_path)
         values ($1, $2, $3, '2026-10-27', '2026-10-28', 'per_second', 'run', $4)",
    )
    .bind(id)
    .bind(owner)
    .bind(strategy)
    .bind(daily_path)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn daily_path(pool: &PgPool, trial: Uuid) -> String {
    sqlx::query_scalar("select daily_path from trial_ledger where id = $1")
        .bind(trial)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn run_row(pool: &PgPool, (owner, strategy): (Uuid, Uuid)) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into runs (id, owner_id, strategy_id, strategy_version, name, date_from, date_to,
                           data_mode, fill_model, status)
         values ($1, $2, $3, 1, 'kept', '2026-10-27', '2026-10-28', 'per_second', 'next_touch', 'queued')",
    )
    .bind(id)
    .bind(owner)
    .bind(strategy)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn audited(pool: &PgPool) -> Vec<serde_json::Value> {
    sqlx::query_scalar(
        "select detail from audit_events where action = 'fresh_start_files' order by id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn the_fresh_start_keeps_each_trial_s_series_and_removes_every_result_folder_without_a_row() {
    let (database, pool) = TestDatabase::migrated().await;
    let data = TempDir::new().unwrap();
    let root = data.path();
    let owned = owner(&pool).await;
    let user = root.join(format!("users/{}", owned.0));
    let (r1, r2, s1, a1, t1, x) = (
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
    );
    let r1_series = format!(
        "users/{}/runs/{r1}/analysis/base/view/daily.parquet",
        owned.0
    );
    write_series(&root.join(&r1_series), 2);
    let original = fs::read(root.join(&r1_series)).unwrap();
    let t3 = trial(&pool, owned, &r1_series).await;
    let r3 = run_row(&pool, owned).await;
    let t2 = trial(&pool, owned, "pending").await;
    let t2_series = format!("users/{}/trials/{t2}.parquet", owned.0);
    sqlx::query("update trial_ledger set daily_path = $2 where id = $1")
        .bind(t2)
        .bind(&t2_series)
        .execute(&pool)
        .await
        .unwrap();
    write_series(&root.join(&t2_series), 2);
    for path in [
        format!("runs/.{r2}.partial/run.json"),
        format!("runs/{r3}/run.json"),
        format!("sweeps/{s1}/sweep.json"),
        format!("analyses/{a1}/report.json"),
        format!("trials/{t1}.parquet"),
        format!(".deleted/{x}/run.json"),
        "notes.txt".to_string(),
    ] {
        touch(&user.join(path));
    }
    let outside = [
        "registry/registry.v1.log",
        "market/daily/NIFTY.parquet",
        "lots/dhan/2026-12-01.csv.zst",
        "tmp/x",
    ];
    for path in outside {
        touch(&root.join(path));
    }
    let first = fresh_start(&pool, root, NOW).await.unwrap();
    let kept = format!("users/{}/trials/{t3}.parquet", owned.0);
    assert!(
        fs::read(root.join(&kept)).ok() == Some(original),
        "t3's series is not kept byte for byte"
    );
    assert_eq!(daily_path(&pool, t3).await, kept);
    for gone in [
        format!("runs/{r1}"),
        format!("runs/.{r2}.partial"),
        format!("sweeps/{s1}"),
        format!("analyses/{a1}"),
        format!("trials/{t1}.parquet"),
        format!(".deleted/{x}"),
    ] {
        assert!(!user.join(&gone).exists(), "{gone} is still there");
    }
    for stays in [format!("runs/{r3}/run.json"), "notes.txt".to_string()] {
        assert!(user.join(&stays).exists(), "{stays} was removed");
    }
    assert!(root.join(&t2_series).exists());
    for path in outside {
        assert!(root.join(path).exists(), "{path} was removed");
    }
    let left = vec![format!("users/{}/notes.txt", owned.0)];
    let expected = FreshStart {
        series_kept: 1,
        runs_removed: 1,
        partials_removed: 1,
        sweeps_removed: 1,
        analyses_removed: 1,
        trials_removed: 1,
        deleted_removed: 1,
        kept_by_row: 3,
        left: left.clone(),
        ..FreshStart::default()
    };
    assert_eq!(first, expected);
    assert_eq!(
        audited(&pool).await,
        [serde_json::to_value(&expected).unwrap()]
    );
    let second = fresh_start(&pool, root, NOW).await.unwrap();
    let nothing = FreshStart {
        kept_by_row: 3,
        left,
        ..FreshStart::default()
    };
    assert_eq!(second, nothing);
    assert_eq!(second.to_string(), nothing.to_string());
    assert!(second.to_string().contains("nothing to copy or remove"));
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn the_fresh_start_refuses_while_an_app_serves() {
    let (database, pool) = TestDatabase::migrated().await;
    let data = TempDir::new().unwrap();
    let owned = owner(&pool).await;
    let orphan = data
        .path()
        .join(format!("users/{}/runs/{}", owned.0, Uuid::now_v7()));
    touch(&orphan.join("run.json"));
    let mut serving = PgConnection::connect(&database.url).await.unwrap();
    sqlx::query(AssertSqlSafe(format!(
        "select pg_advisory_lock_shared({LOCK})"
    )))
    .execute(&mut serving)
    .await
    .unwrap();
    let refused = fresh_start(&pool, data.path(), NOW).await;
    assert!(
        matches!(refused, Err(FreshStartError::Serving)),
        "{refused:?}"
    );
    assert_eq!(
        refused.unwrap_err().to_string(),
        "ssp-app is serving this database: stop it first, since the fresh start removes folders a running app may write"
    );
    assert!(orphan.exists());
    sqlx::query(AssertSqlSafe(format!(
        "select pg_advisory_unlock_shared({LOCK})"
    )))
    .execute(&mut serving)
    .await
    .unwrap();
    let done = fresh_start(&pool, data.path(), NOW).await.unwrap();
    assert_eq!(done.runs_removed, 1);
    assert!(!orphan.exists());
    serving.close().await.unwrap();
    database.drop(Some(pool)).await;
}

async fn alone(url: &str) -> bool {
    let mut connection = PgConnection::connect(url).await.unwrap();
    let taken: bool = sqlx::query_scalar(AssertSqlSafe(format!(
        "select pg_try_advisory_lock({LOCK})"
    )))
    .fetch_one(&mut connection)
    .await
    .unwrap();
    connection.close().await.unwrap();
    taken
}

#[tokio::test]
async fn a_serving_app_holds_the_serving_lock() {
    let app = TestApp::start().await;
    let url = app.database_url().to_string();
    assert!(!alone(&url).await, "a serving app holds no serving lock");
    let (database, pool) = app.stop_serving().await;
    assert!(
        alone(&url).await,
        "a stopped app still holds the serving lock"
    );
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn every_kept_series_reads_at_ssp_schema_2_wherever_it_lay() {
    let (database, pool) = TestDatabase::migrated().await;
    let data = TempDir::new().unwrap();
    let root = data.path();
    let owned = owner(&pool).await;
    let in_run = format!(
        "users/{}/runs/{}/analysis/base/view/daily.parquet",
        owned.0,
        Uuid::now_v7()
    );
    write_series(&root.join(&in_run), 1);
    let copied = trial(&pool, owned, &in_run).await;
    let earlier = trial(&pool, owned, "pending").await;
    let kept_before = format!("users/{}/trials/{earlier}.parquet", owned.0);
    sqlx::query("update trial_ledger set daily_path = $2 where id = $1")
        .bind(earlier)
        .bind(&kept_before)
        .execute(&pool)
        .await
        .unwrap();
    write_series(&root.join(&kept_before), 1);
    let first = fresh_start(&pool, root, NOW).await.unwrap();
    assert_eq!((first.series_kept, first.series_rewritten), (1, 2));
    assert_eq!(daily_path(&pool, earlier).await, kept_before);
    for trial in [copied, earlier] {
        let path = root.join(daily_path(&pool, trial).await);
        assert_eq!(schema_of(&path).unwrap().as_deref(), Some("2"));
        assert_eq!(read_table::<ViewDay>(&path).unwrap(), series());
    }
    let second = fresh_start(&pool, root, NOW).await.unwrap();
    assert_eq!((second.series_kept, second.series_rewritten), (0, 0));
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn the_command_refuses_without_a_data_folder() {
    let (database, pool) = TestDatabase::migrated().await;
    let ran = Command::new(BINARY)
        .args(["admin", "fresh-start"])
        .env_clear()
        .envs(std::env::vars().filter(|(name, _)| !name.starts_with("SSP_")))
        .env("SSP_DATABASE_URL", &database.url)
        .output()
        .unwrap();
    assert_eq!(ran.status.code(), Some(1));
    assert_eq!(
        String::from_utf8(ran.stderr).unwrap(),
        "ssp-app: SSP_APP_DATA_DIR is unset\n"
    );
    database.drop(Some(pool)).await;
}
