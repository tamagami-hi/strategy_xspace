use sqlx::{PgConnection, PgPool};

const SERVING: &str = "ssp_app_serving";

pub async fn serve(pool: &PgPool) -> sqlx::Result<PgConnection> {
    let mut held = pool.acquire().await?.detach();
    sqlx::query("select pg_advisory_lock_shared(hashtext($1))")
        .bind(SERVING)
        .execute(&mut held)
        .await?;
    Ok(held)
}

pub async fn alone(pool: &PgPool) -> sqlx::Result<Option<PgConnection>> {
    let mut held = pool.acquire().await?.detach();
    let taken: bool = sqlx::query_scalar("select pg_try_advisory_lock(hashtext($1))")
        .bind(SERVING)
        .fetch_one(&mut held)
        .await?;
    Ok(taken.then_some(held))
}
