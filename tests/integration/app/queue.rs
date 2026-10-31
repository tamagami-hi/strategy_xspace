use crate::app::START;
use crate::db::TestDatabase;
use serde_json::json;
use sqlx::PgPool;
use sqlx::postgres::PgListener;
use ssp_app::config::{DEFAULT_LIMITS, Limits};
use ssp_app::db::settings::seed_limits;
use ssp_app::jobs::queue::{self, Kind};
use std::collections::HashSet;
use time::Duration;
use uuid::Uuid;

pub async fn queue_db(limits: Limits) -> (TestDatabase, PgPool) {
    let (database, pool) = TestDatabase::migrated().await;
    seed_limits(&pool, &limits).await.unwrap();
    (database, pool)
}

pub async fn user(pool: &PgPool, name: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into users (id, username, email, role, password_hash, must_change_password, \
         active) values ($1, $2, $3, 'user', 'x', false, true)",
    )
    .bind(id)
    .bind(name)
    .bind(format!("{name}@example.com"))
    .execute(pool)
    .await
    .unwrap();
    id
}

async fn enqueue(pool: &PgPool, owner: Option<Uuid>, kind: Kind) -> Uuid {
    let mut connection = pool.acquire().await.unwrap();
    queue::enqueue(&mut connection, owner, kind, &json!({}), START)
        .await
        .unwrap()
        .id
}

async fn status_of(pool: &PgPool, id: Uuid) -> (String, i32, Option<String>, Option<String>) {
    sqlx::query_as("select status, attempts, claimed_by, last_reason from jobs where id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn two_claimers_never_claim_one_job() {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    let held = enqueue(&pool, None, Kind::Analysis).await;
    let free = enqueue(&pool, None, Kind::Analysis).await;
    let mut other = pool.begin().await.unwrap();
    sqlx::query("select id from jobs where id = $1 for update")
        .bind(held)
        .execute(&mut *other)
        .await
        .unwrap();
    let claim = queue::claim(&pool, &[Kind::Analysis], "second", START);
    let claimed = tokio::time::timeout(std::time::Duration::from_secs(2), claim).await;
    assert!(
        claimed.is_ok(),
        "the claim waited for the job another claimer holds"
    );
    assert_eq!(claimed.unwrap().unwrap().map(|job| job.id), Some(free));
    other.rollback().await.unwrap();
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn claims_wait_for_each_other_so_the_limits_are_counted_once() {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    let job = enqueue(&pool, None, Kind::Analysis).await;
    let mut other = pool.begin().await.unwrap();
    sqlx::query("select pg_advisory_xact_lock($1)")
        .bind(queue::CLAIM_LOCK)
        .execute(&mut *other)
        .await
        .unwrap();
    let waiting = tokio::spawn({
        let pool = pool.clone();
        async move {
            queue::claim(&pool, &[Kind::Analysis], "w", START)
                .await
                .unwrap()
        }
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    assert!(
        !waiting.is_finished(),
        "a claim ran while another claim held the lock"
    );
    other.commit().await.unwrap();
    let claimed = tokio::time::timeout(std::time::Duration::from_secs(5), waiting)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(claimed.map(|job| job.id), Some(job));
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_job_left_by_a_crash_is_claimed_again_after_its_lease_and_counts_an_attempt() {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    let job = enqueue(&pool, None, Kind::RegistryCheck).await;
    let kinds = [Kind::RegistryCheck];
    queue::claim(&pool, &kinds, "crashed", START)
        .await
        .unwrap()
        .unwrap();
    let almost = START + Duration::seconds(59);
    assert_eq!(queue::release_lapsed(&pool, almost).await.unwrap().len(), 0);
    assert!(
        queue::claim(&pool, &kinds, "next", almost)
            .await
            .unwrap()
            .is_none()
    );
    let lapsed = START + Duration::seconds(61);
    assert_eq!(queue::release_lapsed(&pool, lapsed).await.unwrap().len(), 1);
    assert_eq!(
        status_of(&pool, job).await,
        ("queued".into(), 1, None, Some("lease_lapsed".into()))
    );
    let again = queue::claim(&pool, &kinds, "next", lapsed)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(again.id, job);
    assert_eq!(status_of(&pool, job).await.1, 1);
    assert_eq!(status_of(&pool, job).await.2.as_deref(), Some("next"));
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_renewed_lease_does_not_lapse() {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    let job = enqueue(&pool, None, Kind::RegistryCheck).await;
    queue::claim(&pool, &[Kind::RegistryCheck], "alive", START)
        .await
        .unwrap();
    let later = START + Duration::seconds(50);
    assert!(queue::renew(&pool, job, "alive", later).await.unwrap());
    assert!(
        !queue::renew(&pool, job, "someone-else", later)
            .await
            .unwrap()
    );
    let after_first_lease = START + Duration::seconds(61);
    assert_eq!(
        queue::release_lapsed(&pool, after_first_lease)
            .await
            .unwrap()
            .len(),
        0
    );
    assert_eq!(status_of(&pool, job).await.0, "claimed");
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_job_whose_lease_lapses_on_every_attempt_fails() {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    let job = enqueue(&pool, None, Kind::RegistryCheck).await;
    let mut now = START;
    for attempt in 1..=3 {
        queue::claim(&pool, &[Kind::RegistryCheck], "flaky", now)
            .await
            .unwrap()
            .unwrap();
        now += Duration::seconds(61);
        assert_eq!(
            queue::release_lapsed(&pool, now).await.unwrap().len(),
            1,
            "attempt {attempt}"
        );
    }
    let (status, attempts, _, _) = status_of(&pool, job).await;
    assert_eq!((status.as_str(), attempts), ("failed", 3));
    let error: Option<String> = sqlx::query_scalar("select error from jobs where id = $1")
        .bind(job)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(
        error.as_deref(),
        Some("its lease lapsed on each of 3 attempts")
    );
    assert!(
        queue::claim(&pool, &[Kind::RegistryCheck], "flaky", now)
            .await
            .unwrap()
            .is_none()
    );
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn the_per_user_and_global_limits_hold_under_concurrent_claims() {
    let (database, pool) = queue_db(Limits {
        jobs_per_user: 1,
        builder_jobs: 2,
        analysis_jobs: 2,
    })
    .await;
    let mut owners = Vec::new();
    for name in ["ann", "ben", "cat"] {
        let owner = user(&pool, name).await;
        for _ in 0..3 {
            enqueue(&pool, Some(owner), Kind::BuilderRun).await;
        }
        owners.push(owner);
    }
    let claims = (0..12).map(|index| {
        let pool = pool.clone();
        tokio::spawn(async move {
            queue::claim(&pool, &[Kind::BuilderRun], &format!("w{index}"), START)
                .await
                .unwrap()
        })
    });
    let mut claimed = Vec::new();
    for claim in claims {
        claimed.extend(claim.await.unwrap());
    }
    assert_eq!(claimed.len(), 2);
    let mut distinct = HashSet::new();
    for job in &claimed {
        let owner: Uuid = sqlx::query_scalar("select owner_id from jobs where id = $1")
            .bind(job.id)
            .fetch_one(&pool)
            .await
            .unwrap();
        distinct.insert(owner);
    }
    assert_eq!(distinct.len(), 2);
    assert!(
        distinct.contains(&owners[0]),
        "the oldest queued work goes first"
    );
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn system_jobs_run_one_at_a_time_and_count_against_no_users_limit() {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    let owner = user(&pool, "ann").await;
    enqueue(&pool, Some(owner), Kind::BuilderRun).await;
    enqueue(&pool, None, Kind::Transcode).await;
    enqueue(&pool, None, Kind::Transcode).await;
    let kinds = [Kind::BuilderRun, Kind::Transcode];
    let mut kinds_claimed = Vec::new();
    while let Some(job) = queue::claim(&pool, &kinds, "w", START).await.unwrap() {
        kinds_claimed.push(job.kind);
    }
    kinds_claimed.sort();
    assert_eq!(kinds_claimed, ["builder_run", "transcode"]);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_builder_job_waits_while_a_registry_check_is_queued_or_running() {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    let owner = user(&pool, "ann").await;
    enqueue(&pool, Some(owner), Kind::BuilderRun).await;
    enqueue(&pool, None, Kind::RegistryCheck).await;
    let builders = [Kind::BuilderRun];
    assert!(
        queue::claim(&pool, &builders, "w", START)
            .await
            .unwrap()
            .is_none()
    );
    let checks = [Kind::RegistryCheck];
    let check = queue::claim(&pool, &checks, "w", START)
        .await
        .unwrap()
        .unwrap();
    assert!(
        queue::claim(&pool, &builders, "w", START)
            .await
            .unwrap()
            .is_none()
    );
    let mut connection = pool.acquire().await.unwrap();
    queue::finish(&mut connection, check.id, "w", "done", None, None, START)
        .await
        .unwrap();
    drop(connection);
    let claimed = queue::claim(&pool, &builders, "w", START).await.unwrap();
    assert_eq!(claimed.map(|job| job.kind), Some("builder_run".to_string()));
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn without_its_settings_row_no_builder_job_is_claimed() {
    let (database, pool) = TestDatabase::migrated().await;
    let owner = user(&pool, "ann").await;
    enqueue(&pool, Some(owner), Kind::BuilderRun).await;
    assert!(
        queue::claim(&pool, &[Kind::BuilderRun], "w", START)
            .await
            .unwrap()
            .is_none()
    );
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn enqueueing_notifies_ssp_jobs_with_the_kind() {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    let mut listener = PgListener::connect_with(&pool).await.unwrap();
    listener.listen("ssp_jobs").await.unwrap();
    enqueue(&pool, None, Kind::RegistryCheck).await;
    let waited = tokio::time::timeout(std::time::Duration::from_secs(5), listener.recv()).await;
    assert!(waited.is_ok(), "no notification on ssp_jobs within 5 s");
    let notified = waited.unwrap().unwrap();
    assert_eq!(notified.payload(), "registry_check");
    drop(listener);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_requeue_at_the_open_counts_a_requeue_and_no_attempt() {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    let job = enqueue(&pool, None, Kind::RegistryCheck).await;
    queue::claim(&pool, &[Kind::RegistryCheck], "w", START)
        .await
        .unwrap();
    assert!(
        queue::requeue(&pool, job, "w", Some("requeued_at_open"))
            .await
            .unwrap()
    );
    let row: (String, i32, i32, Option<String>) =
        sqlx::query_as("select status, attempts, requeues, last_reason from jobs where id = $1")
            .bind(job)
            .fetch_one(&pool)
            .await
            .unwrap();
    assert_eq!(
        row,
        ("queued".into(), 0, 1, Some("requeued_at_open".into()))
    );
    assert!(
        !queue::requeue(&pool, job, "w", Some("requeued_at_open"))
            .await
            .unwrap()
    );
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn the_limits_are_seeded_once_and_then_left_to_the_admin() {
    let (database, pool) = TestDatabase::migrated().await;
    assert_eq!(seed_limits(&pool, &DEFAULT_LIMITS).await.unwrap(), 3);
    sqlx::query("update settings set value = '5' where key = 'max_builder_jobs'")
        .execute(&pool)
        .await
        .unwrap();
    let again = Limits {
        builder_jobs: 9,
        ..DEFAULT_LIMITS
    };
    assert_eq!(seed_limits(&pool, &again).await.unwrap(), 0);
    let rows: Vec<(String, serde_json::Value)> =
        sqlx::query_as("select key, value from settings order by key")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(
        rows,
        [
            ("max_analysis_jobs".to_string(), json!(2)),
            ("max_builder_jobs".to_string(), json!(5)),
            ("max_jobs_per_user".to_string(), json!(1)),
        ]
    );
    database.drop(Some(pool)).await;
}
