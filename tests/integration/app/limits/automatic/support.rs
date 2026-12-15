use super::*;

pub async fn stored(pool: &PgPool, owner: Uuid, strategy: Uuid) -> Uuid {
    let mut transaction = pool.begin().await.unwrap();
    let run = NewRun {
        owner,
        strategy_id: strategy,
        strategy_version: 1,
        name: "completed follow-up fixture",
        date_from: date!(2026 - 10 - 26),
        date_to: date!(2026 - 10 - 28),
        data_mode: "per_second",
        bar_timeframe: None,
        fill_model: "next_touch",
        fill_delay_seconds: None,
        capital_paise: None,
        benchmark_sharpe: None,
        brokerage_plan_id: None,
        include_untrusted_days: false,
        special_sessions: "include",
        candles: None,
        holdout_spent: false,
    };
    let id = runs::insert(&mut transaction, &run, START).await.unwrap();
    runs::mark_done(
        &mut transaction,
        id,
        &json!({"days_total": 3, "results_bytes": 7, "metrics": {"retained": true}}),
        START,
    )
    .await
    .unwrap();
    transaction.commit().await.unwrap();
    id
}

pub async fn follow(pool: &PgPool, run: Uuid, now: time::OffsetDateTime) -> Option<(Uuid, Uuid)> {
    let mut connection = pool.acquire().await.unwrap();
    analysis::queue_full(&mut connection, run, None, "stored/base", now)
        .await
        .unwrap()
}

pub async fn jobs(pool: &PgPool, run: Uuid) -> Vec<(Uuid, Uuid)> {
    sqlx::query_as(
        "select a.id, j.id from analyses a join jobs j on j.kind = 'analysis' \
         and j.owner_id = a.owner_id and j.target->>'analysis_id' = a.id::text \
         where a.subject_kind = 'run' and a.kind = 'full' and a.subject_ids = array[$1] \
         order by j.created_at, j.id",
    )
    .bind(run)
    .fetch_all(pool)
    .await
    .unwrap()
}

pub async fn intents(pool: &PgPool, run: Uuid) -> Vec<(Uuid, String)> {
    sqlx::query_as(
        "select id, status from analyses where subject_kind = 'run' and kind = 'full' \
         and subject_ids = array[$1] order by created_at, id",
    )
    .bind(run)
    .fetch_all(pool)
    .await
    .unwrap()
}

pub async fn recent(work: &Work) -> i64 {
    sqlx::query_scalar("select count(*) from jobs where owner_id = $1 and created_at > $2")
        .bind(work.owner_id)
        .bind(work.app.clock.now() - Duration::minutes(1))
        .fetch_one(&work.app.pool)
        .await
        .unwrap()
}

pub async fn wait_for_job(pool: &PgPool, run: Uuid) -> (Uuid, Uuid) {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(5);
    loop {
        let found = jobs(pool, run).await;
        if !found.is_empty() {
            assert_eq!(found.len(), 1, "a follow-up was duplicated");
            return found[0];
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the follow-up was lost"
        );
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
}

pub async fn ticking(app: &TestApp) -> tokio::task::JoinHandle<()> {
    let pool = sqlx::postgres::PgPoolOptions::new()
        .max_connections(2)
        .connect(app.database_url())
        .await
        .unwrap();
    tokio::spawn(
        Runner {
            pool,
            clock: app.clock.clone(),
            worker: Uuid::now_v7().to_string(),
            handlers: HashMap::new(),
            tick: Wait::from_millis(20),
            archive: None,
            data: None,
            span_configured: false,
            rates: None,
            candles: None,
            gauge: Arc::new(Readings::default()),
        }
        .run(),
    )
}

pub async fn stop(runner: tokio::task::JoinHandle<()>) {
    runner.abort();
    let _ = runner.await;
}
