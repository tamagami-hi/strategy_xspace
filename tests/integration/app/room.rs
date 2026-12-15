use crate::app::{START, TestClock};
use crate::db::TestDatabase;
use crate::queue::{queue_db, user};
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_app::config::Limits;
use ssp_app::jobs::queue::{self, Kind};
use ssp_app::jobs::room::{CpuQuota, Gauge, Readings};
use ssp_app::jobs::runner::{Handler, Outcome, Runner};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration as Wait;
use uuid::Uuid;

const MIB: u64 = 1_048_576;
const GIB: u64 = 1024 * MIB;
const BUDGET_MIB: u64 = 1024;
const BUDGET: u64 = BUDGET_MIB * MIB;
const OLD_CAPS: Limits = Limits {
    jobs_per_user: 1,
    builder_jobs: 1,
    analysis_jobs: 1,
};

fn roomy() -> Readings {
    Readings {
        memory_limit: Some(12 * GIB),
        memory_used: Some(GIB),
        host_available: Some(40 * GIB),
        host_total: Some(60 * GIB),
        cpu_quota: Some(CpuQuota {
            quota: 600_000,
            period: 100_000,
        }),
    }
}

struct NeverRead;

impl Gauge for NeverRead {
    fn read(&self) -> Readings {
        panic!("a claim outside room mode read the container's figures")
    }
}

async fn set(pool: &PgPool, key: &str, value: Value) {
    sqlx::query(
        "insert into settings (key, value) values ($1, $2) \
         on conflict (key) do update set value = excluded.value",
    )
    .bind(key)
    .bind(value)
    .execute(pool)
    .await
    .unwrap();
}

async fn room_db(by_room: Option<bool>, budget_mib: Option<u64>) -> (TestDatabase, PgPool) {
    let (database, pool) = queue_db(OLD_CAPS).await;
    if let Some(on) = by_room {
        set(&pool, "job_room", json!(on)).await;
    }
    if let Some(mib) = budget_mib {
        set(&pool, "builder_job_memory_mib", json!(mib)).await;
    }
    (database, pool)
}

async fn enqueue(pool: &PgPool, owner: Option<Uuid>, kind: Kind) -> Uuid {
    let mut connection = pool.acquire().await.unwrap();
    queue::enqueue(&mut connection, owner, kind, &json!({}), START)
        .await
        .unwrap()
        .id
}

async fn claim_all(pool: &PgPool, kinds: &[Kind], gauge: &dyn Gauge) -> Vec<Uuid> {
    let mut claimed = Vec::new();
    while let Some(job) = queue::claim_measured(pool, kinds, "w", START, gauge)
        .await
        .unwrap()
    {
        claimed.push(job.id);
    }
    claimed
}

async fn finish(pool: &PgPool, id: Uuid) {
    let mut connection = pool.acquire().await.unwrap();
    queue::finish(&mut connection, id, "w", "done", None, None, START)
        .await
        .unwrap();
}

#[tokio::test]
async fn after_hours_one_user_starts_a_builder_job_per_core_past_the_old_caps() {
    let (database, pool) = room_db(Some(true), Some(BUDGET_MIB)).await;
    let ann = user(&pool, "ann").await;
    for _ in 0..8 {
        enqueue(&pool, Some(ann), Kind::BuilderRun).await;
    }
    let claimed = claim_all(&pool, &[Kind::BuilderRun], &roomy()).await;
    assert_eq!(claimed.len(), 6, "one builder job per core of six");
    let owners: Vec<Uuid> =
        sqlx::query_scalar("select owner_id from jobs where status = 'claimed'")
            .fetch_all(&pool)
            .await
            .unwrap();
    assert_eq!(owners, vec![ann; 6], "one user, above the old cap of 4");
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn each_gate_that_fails_holds_the_builder_job_and_it_starts_once_they_all_pass() {
    let (database, pool) = room_db(Some(true), Some(BUDGET_MIB)).await;
    let ann = user(&pool, "ann").await;
    enqueue(&pool, Some(ann), Kind::Sweep).await;
    let failing = [
        (
            "the container's free memory",
            Readings {
                memory_used: Some(12 * GIB - BUDGET + 1),
                ..roomy()
            },
        ),
        (
            "the box's fifth kept free",
            Readings {
                host_available: Some(12 * GIB + BUDGET - 1),
                ..roomy()
            },
        ),
        (
            "the container's cores",
            Readings {
                cpu_quota: Some(CpuQuota {
                    quota: 0,
                    period: 100_000,
                }),
                ..roomy()
            },
        ),
        ("unread figures", Readings::default()),
    ];
    for (gate, readings) in failing {
        let claimed = queue::claim_measured(&pool, &Kind::BUILDERS, "w", START, &readings)
            .await
            .unwrap();
        assert!(claimed.is_none(), "{gate} did not hold the job");
    }
    let edge = Readings {
        memory_used: Some(12 * GIB - BUDGET),
        host_available: Some(12 * GIB + BUDGET),
        ..roomy()
    };
    let claimed = queue::claim_measured(&pool, &Kind::BUILDERS, "w", START, &edge)
        .await
        .unwrap();
    assert_eq!(claimed.map(|job| job.kind), Some("sweep".to_string()));
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_claimed_job_keeps_its_budget_reserved_until_it_ends() {
    let (database, pool) = room_db(Some(true), Some(BUDGET_MIB)).await;
    let ann = user(&pool, "ann").await;
    for kind in [Kind::BuilderRun, Kind::WalkForward, Kind::MarketRead] {
        enqueue(&pool, Some(ann), kind).await;
    }
    let two_budgets = Readings {
        memory_limit: Some(GIB + 2 * BUDGET),
        ..roomy()
    };
    let claimed = claim_all(&pool, &Kind::BUILDERS, &two_budgets).await;
    assert_eq!(
        claimed.len(),
        2,
        "the container's use has not grown yet, but two budgets are spoken for"
    );
    finish(&pool, claimed[0]).await;
    assert_eq!(
        claim_all(&pool, &Kind::BUILDERS, &two_budgets).await.len(),
        1
    );
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn without_a_budget_row_room_mode_holds_every_builder_job() {
    let (database, pool) = room_db(Some(true), None).await;
    let ann = user(&pool, "ann").await;
    enqueue(&pool, Some(ann), Kind::BuilderRun).await;
    assert!(
        claim_all(&pool, &[Kind::BuilderRun], &roomy())
            .await
            .is_empty()
    );
    set(&pool, "builder_job_memory_mib", json!(0)).await;
    assert!(
        claim_all(&pool, &[Kind::BuilderRun], &roomy())
            .await
            .is_empty()
    );
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn with_room_mode_off_the_count_settings_hold_as_before() {
    let (database, pool) = room_db(Some(false), Some(BUDGET_MIB)).await;
    let ann = user(&pool, "ann").await;
    for _ in 0..3 {
        enqueue(&pool, Some(ann), Kind::BuilderRun).await;
    }
    assert_eq!(
        claim_all(&pool, &[Kind::BuilderRun], &NeverRead)
            .await
            .len(),
        1
    );
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn the_live_claim_keeps_its_counts_and_never_reads_the_container() {
    let (database, pool) = queue_db(Limits {
        jobs_per_user: 1,
        builder_jobs: 2,
        analysis_jobs: 2,
    })
    .await;
    let (ann, ben, cat) = (
        user(&pool, "ann").await,
        user(&pool, "ben").await,
        user(&pool, "cat").await,
    );
    for owner in [ann, ann, ben, cat] {
        enqueue(&pool, Some(owner), Kind::BuilderRun).await;
    }
    let claimed = claim_all(&pool, &Kind::BUILDERS, &NeverRead).await;
    assert_eq!(claimed.len(), 2);
    let owners: Vec<Uuid> = sqlx::query_scalar(
        "select owner_id from jobs where status = 'claimed' order by created_at, id",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    assert_eq!(owners, [ann, ben], "one per user, two in all, oldest first");
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn room_mode_still_waits_for_a_registry_check_and_counts_analyses() {
    let (database, pool) = room_db(Some(true), Some(BUDGET_MIB)).await;
    let ann = user(&pool, "ann").await;
    enqueue(&pool, Some(ann), Kind::BuilderRun).await;
    let check = enqueue(&pool, None, Kind::RegistryCheck).await;
    assert!(
        claim_all(&pool, &[Kind::BuilderRun], &roomy())
            .await
            .is_empty()
    );
    sqlx::query("update jobs set status = 'done' where id = $1")
        .bind(check)
        .execute(&pool)
        .await
        .unwrap();
    assert_eq!(
        claim_all(&pool, &[Kind::BuilderRun], &roomy()).await.len(),
        1
    );
    for _ in 0..2 {
        enqueue(&pool, Some(ann), Kind::Analysis).await;
    }
    assert_eq!(
        claim_all(&pool, &[Kind::Analysis], &roomy()).await.len(),
        1,
        "max_analysis_jobs still counts analyses"
    );
    database.drop(Some(pool)).await;
}

fn forever(started: Arc<AtomicUsize>) -> Handler {
    Arc::new(move |_job| {
        let started = started.clone();
        Box::pin(async move {
            started.fetch_add(1, Ordering::SeqCst);
            std::future::pending::<Outcome>().await
        })
    })
}

#[tokio::test]
async fn the_runner_judges_room_by_its_own_gauge() {
    let (database, pool) = room_db(Some(true), Some(BUDGET_MIB)).await;
    let ann = user(&pool, "ann").await;
    for _ in 0..3 {
        enqueue(&pool, Some(ann), Kind::BuilderRun).await;
    }
    let started = Arc::new(AtomicUsize::new(0));
    let two_cores = Readings {
        cpu_quota: Some(CpuQuota {
            quota: 200_000,
            period: 100_000,
        }),
        ..roomy()
    };
    let runner = Runner {
        pool: pool.clone(),
        clock: TestClock::at(START),
        worker: "room-runner".to_string(),
        handlers: HashMap::from([(Kind::BuilderRun, forever(started.clone()))]),
        tick: Wait::from_millis(20),
        archive: None,
        data: None,
        span_configured: false,
        rates: None,
        candles: None,
        gauge: Arc::new(two_cores),
    };
    let running = tokio::spawn(runner.run());
    let deadline = tokio::time::Instant::now() + Wait::from_secs(5);
    while started.load(Ordering::SeqCst) < 2 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "no two jobs started"
        );
        tokio::time::sleep(Wait::from_millis(10)).await;
    }
    tokio::time::sleep(Wait::from_millis(300)).await;
    assert_eq!(started.load(Ordering::SeqCst), 2, "a third job had no core");
    let queued: i64 = sqlx::query_scalar("select count(*) from jobs where status = 'queued'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(queued, 1);
    running.abort();
    let _ = running.await;
    database.drop(Some(pool)).await;
}
