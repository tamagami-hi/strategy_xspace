use crate::config::Limits;
use serde_json::json;
use sqlx::PgPool;

pub const MAX_JOBS_PER_USER: &str = "max_jobs_per_user";
pub const MAX_BUILDER_JOBS: &str = "max_builder_jobs";
pub const MAX_ANALYSIS_JOBS: &str = "max_analysis_jobs";

pub async fn seed_limits(pool: &PgPool, limits: &Limits) -> sqlx::Result<u64> {
    let mut seeded = 0;
    for (key, value) in [
        (MAX_JOBS_PER_USER, limits.jobs_per_user),
        (MAX_BUILDER_JOBS, limits.builder_jobs),
        (MAX_ANALYSIS_JOBS, limits.analysis_jobs),
    ] {
        seeded += sqlx::query(
            "insert into settings (key, value) values ($1, $2) on conflict (key) do nothing",
        )
        .bind(key)
        .bind(json!(value))
        .execute(pool)
        .await?
        .rows_affected();
    }
    Ok(seeded)
}
