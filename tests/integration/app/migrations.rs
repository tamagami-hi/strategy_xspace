use crate::db::TestDatabase;
use sqlx::{PgPool, Row};
use uuid::Uuid;

const CHECK_VIOLATION: &str = "23514";
const UNIQUE_VIOLATION: &str = "23505";
const RAISED_EXCEPTION: &str = "P0001";

fn sqlstate(error: sqlx::Error) -> String {
    error
        .as_database_error()
        .and_then(|database| database.code())
        .map(|code| code.to_string())
        .unwrap_or_else(|| panic!("not a database error: {error}"))
}

async fn user(pool: &PgPool, username: &str) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into users (id, username, email, role, password_hash, must_change_password, active)
         values ($1, $2, $3, 'user', 'argon2id-hash', false, true)",
    )
    .bind(id)
    .bind(username)
    .bind(format!("{}@strategyspace.test", username.to_lowercase()))
    .execute(pool)
    .await?;
    Ok(id)
}

async fn strategy(pool: &PgPool, owner: Uuid) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into strategies (id, owner_id, name, latest_version, archived)
         values ($1, $2, 'straddle', 1, false)",
    )
    .bind(id)
    .bind(owner)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into strategy_versions (strategy_id, version, owner_id, created_by, spec, schema_version)
         values ($1, 1, $2, $2, '{\"legs\": []}', 1)",
    )
    .bind(id)
    .bind(owner)
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn run(
    pool: &PgPool,
    owner: Uuid,
    strategy: Uuid,
    data_mode: &str,
) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into runs (id, owner_id, strategy_id, strategy_version, name, date_from, date_to,
                           data_mode, fill_model, status)
         values ($1, $2, $3, 1, 'every day', '2026-09-01', '2026-10-28', $4, 'next_touch', 'queued')",
    )
    .bind(id)
    .bind(owner)
    .bind(strategy)
    .bind(data_mode)
    .execute(pool)
    .await?;
    Ok(id)
}

async fn adjustment(pool: &PgPool, owner: Uuid, strategy: Uuid, run: Uuid) -> Uuid {
    let trial = Uuid::now_v7();
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into trial_ledger (id, owner_id, strategy_id, from_date, to_date, data_mode, source,
                                   run_id, adjustment_id, daily_path)
         values ($1, $2, $3, '2026-09-01', '2026-10-28', 'per_second', 'adjustment', $4, $5, 'daily.parquet')",
    )
    .bind(trial)
    .bind(owner)
    .bind(strategy)
    .bind(run)
    .bind(id)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into run_adjustments (id, run_id, owner_id, created_by, settings, settings_hash,
                                      trial_id, metrics)
         values ($1, $2, $3, $3, '{\"slippage_pct_ppb\": 5000000}', '\\x01', $4, '{}')",
    )
    .bind(id)
    .bind(run)
    .bind(owner)
    .bind(trial)
    .execute(pool)
    .await
    .unwrap();
    id
}

#[tokio::test]
async fn an_empty_database_takes_the_first_migration() {
    let database = TestDatabase::empty().await;
    let pool = ssp_app::db::connect_and_migrate(&database.url)
        .await
        .unwrap();
    let first: (i64, String, bool) = sqlx::query_as(
        "select version, description, success from _sqlx_migrations order by version limit 1",
    )
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(first, (1, "init".to_string(), true));
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_release_starts_on_the_schema_its_successor_migrated() {
    let (database, pool) = TestDatabase::migrated().await;
    sqlx::query(
        "insert into _sqlx_migrations (version, description, success, checksum, execution_time)
         values (999999, 'a later release', true, '\\x00', 0)",
    )
    .execute(&pool)
    .await
    .unwrap();
    let rolled_back = ssp_app::db::connect_and_migrate(&database.url).await;
    assert!(
        rolled_back.is_ok(),
        "the previous release must start after a rollback: {:?}",
        rolled_back.as_ref().err()
    );
    rolled_back.unwrap().close().await;
    database.drop(Some(pool)).await;
}

async fn account_without_an_email(pool: &PgPool, username: &str) -> Result<Uuid, sqlx::Error> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into users (id, username, role, password_hash, must_change_password, active)
         values ($1, $2, 'user', 'argon2id-hash', true, true)",
    )
    .bind(id)
    .bind(username)
    .execute(pool)
    .await?;
    Ok(id)
}

#[tokio::test]
async fn an_account_made_without_an_email_reads_as_the_previous_release_reads_it() {
    let (database, pool) = TestDatabase::migrated().await;
    let mut fillers = Vec::new();
    for username in ["ann", "bob"] {
        let made = account_without_an_email(&pool, username).await;
        assert!(made.is_ok(), "{username}: {:?}", made.err());
        let filler: String = sqlx::query_scalar("select email from users where id = $1")
            .bind(made.unwrap())
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(
            !filler.contains('@'),
            "{filler} could match an Access email"
        );
        fillers.push(filler);
    }
    assert_ne!(fillers[0], fillers[1]);
    let previous = user(&pool, "veteran").await;
    assert!(previous.is_ok(), "{:?}", previous.err());
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_strategy_version_is_never_updated() {
    let (database, pool) = TestDatabase::migrated().await;
    let owner = user(&pool, "trader").await.unwrap();
    let strategy = strategy(&pool, owner).await;
    let refused = sqlx::query("update strategy_versions set spec = '{}' where strategy_id = $1")
        .bind(strategy)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(refused), RAISED_EXCEPTION);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn an_adjustment_changes_only_its_analysis_id() {
    let (database, pool) = TestDatabase::migrated().await;
    let owner = user(&pool, "trader").await.unwrap();
    let strategy = strategy(&pool, owner).await;
    let run = run(&pool, owner, strategy, "per_second").await.unwrap();
    let adjustment = adjustment(&pool, owner, strategy, run).await;
    let refused = sqlx::query("update run_adjustments set settings = '{}' where id = $1")
        .bind(adjustment)
        .execute(&pool)
        .await
        .unwrap_err();
    assert_eq!(sqlstate(refused), RAISED_EXCEPTION);
    let analysis = Uuid::now_v7();
    let updated = sqlx::query("update run_adjustments set analysis_id = $1 where id = $2")
        .bind(analysis)
        .bind(adjustment)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(updated.rows_affected(), 1);
    let stored: Uuid = sqlx::query("select analysis_id from run_adjustments where id = $1")
        .bind(adjustment)
        .fetch_one(&pool)
        .await
        .unwrap()
        .get(0);
    assert_eq!(stored, analysis);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn an_upper_case_username_is_refused() {
    let (database, pool) = TestDatabase::migrated().await;
    let refused = user(&pool, "Trader").await.unwrap_err();
    assert_eq!(sqlstate(refused), CHECK_VIOLATION);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_brokerage_plan_without_a_price_is_refused() {
    let (database, pool) = TestDatabase::migrated().await;
    let refused = sqlx::query(
        "insert into brokerage_plans (name, instrument_kind, effective_from, source, note)
         values ('flat', 'index_option', '2026-10-01', 'the broker''s page', '')",
    )
    .execute(&pool)
    .await
    .unwrap_err();
    assert_eq!(sqlstate(refused), CHECK_VIOLATION);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_strategy_holds_one_unspent_holdout_at_a_time() {
    let (database, pool) = TestDatabase::migrated().await;
    let owner = user(&pool, "trader").await.unwrap();
    let strategy = strategy(&pool, owner).await;
    let lock = || {
        sqlx::query(
            "insert into holdouts (id, owner_id, strategy_id, from_date, to_date, locked_at)
             values ($1, $2, $3, '2026-10-01', '2026-10-28', now())",
        )
        .bind(Uuid::now_v7())
        .bind(owner)
        .bind(strategy)
    };
    lock().execute(&pool).await.unwrap();
    let refused = lock().execute(&pool).await.unwrap_err();
    assert_eq!(sqlstate(refused), UNIQUE_VIOLATION);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_strategy_this_release_hides_is_archived_for_the_previous_one_and_frees_its_name() {
    let (database, pool) = TestDatabase::migrated().await;
    let owner = user(&pool, "ann").await.unwrap();
    let hidden = strategy(&pool, owner).await;
    let kept: Option<bool> =
        sqlx::query_scalar("select removed_at is null from strategies where id = $1")
            .bind(hidden)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(kept, Some(true), "a row the previous release inserts");
    let mut connection = pool.acquire().await.unwrap();
    let at = time::macros::datetime!(2026-11-23 18:00 UTC);
    ssp_app::db::strategy_delete::hide(&mut connection, hidden, at)
        .await
        .unwrap();
    drop(connection);
    let listed: i64 = sqlx::query_scalar(
        "select count(*) from strategies s join users o on o.id = s.owner_id
         where s.owner_id = $1 and (false or not s.archived)",
    )
    .bind(owner)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(listed, 0);
    assert_ne!(strategy(&pool, owner).await, hidden, "its name is free");
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_run_names_a_known_data_mode() {
    let (database, pool) = TestDatabase::migrated().await;
    let owner = user(&pool, "trader").await.unwrap();
    let strategy = strategy(&pool, owner).await;
    run(&pool, owner, strategy, "per_second").await.unwrap();
    let refused = run(&pool, owner, strategy, "tick").await.unwrap_err();
    assert_eq!(sqlstate(refused), CHECK_VIOLATION);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_run_stored_with_a_fill_delay_reads_as_the_previous_release_reads_it() {
    let (database, pool) = TestDatabase::migrated().await;
    let owner = user(&pool, "ann").await.unwrap();
    let strategy = strategy(&pool, owner).await;
    let delayed = run(&pool, owner, strategy, "per_second").await.unwrap();
    sqlx::query("update runs set fill_delay_seconds = 5 where id = $1")
        .bind(delayed)
        .execute(&pool)
        .await
        .unwrap();
    let previous = run(&pool, owner, strategy, "per_second").await.unwrap();
    let read: Vec<(Uuid, String)> = sqlx::query_as(
        "select r.id, r.fill_model from runs r join users u on u.id = r.owner_id
         where r.id = any($1) order by r.id",
    )
    .bind(vec![delayed, previous])
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(read.len(), 2);
    assert!(read.iter().all(|(_, model)| model == "next_touch"));
    let stored: Option<i32> =
        sqlx::query_scalar("select fill_delay_seconds from runs where id = $1")
            .bind(previous)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(stored, None);
    let negative = sqlx::query("update runs set fill_delay_seconds = -1 where id = $1")
        .bind(delayed)
        .execute(&pool)
        .await;
    assert_eq!(sqlstate(negative.unwrap_err()), CHECK_VIOLATION);
    database.drop(Some(pool)).await;
}

const PREVIOUS_RUN_SELECT: &str = "select r.id, r.owner_id, u.username, r.strategy_id, s.name, \
    r.strategy_version, r.name, r.date_from, r.date_to, r.data_mode, r.bar_timeframe, \
    r.fill_model, r.fill_delay_seconds, r.capital_paise, r.benchmark_sharpe, r.brokerage_plan_id, \
    r.include_untrusted_days, r.special_sessions, r.holdout_spent, r.rate_table_as_of, \
    r.cost_rows_unverified, r.status, r.current_adjustment_id, r.sweep_id, r.metrics, \
    r.days_total, r.days_done, r.error, r.created_at, r.started_at, r.finished_at \
    from runs r join users u on u.id = r.owner_id join strategies s on s.id = r.strategy_id \
    where r.id = any($1)";

#[tokio::test]
async fn the_previous_release_inserts_and_reads_runs_beside_their_candles() {
    let (database, pool) = TestDatabase::migrated().await;
    let owner = user(&pool, "carol").await.unwrap();
    let strategy = strategy(&pool, owner).await;
    let inserted = run(&pool, owner, strategy, "per_second").await;
    assert!(
        inserted.is_ok(),
        "the previous release's insert: {inserted:?}"
    );
    let (previous, ohlc) = (
        inserted.unwrap(),
        run(&pool, owner, strategy, "ohlc").await.unwrap(),
    );
    let candles = serde_json::json!({"path": "colour", "slippage_paise": 50, "iv": null});
    let set = |id: Uuid, value: serde_json::Value| {
        sqlx::query("update runs set candles = $2 where id = $1")
            .bind(id)
            .bind(value)
            .execute(&pool)
    };
    set(ohlc, candles.clone()).await.unwrap();
    let read = sqlx::query(PREVIOUS_RUN_SELECT)
        .bind(vec![previous, ohlc])
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(read.len(), 2);
    let stored: Vec<Option<serde_json::Value>> =
        sqlx::query_scalar("select candles from runs where id = any($1) order by id")
            .bind(vec![previous, ohlc])
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(stored, [None, Some(candles.clone())]);
    let refused = set(previous, candles).await.unwrap_err();
    assert_eq!(sqlstate(refused), CHECK_VIOLATION);
    let not_an_object = set(ohlc, serde_json::json!("colour")).await.unwrap_err();
    assert_eq!(sqlstate(not_an_object), CHECK_VIOLATION);
    database.drop(Some(pool)).await;
}
