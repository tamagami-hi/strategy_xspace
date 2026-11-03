use super::*;
use sqlx::postgres::PgPoolOptions;
use time::macros::datetime;

#[tokio::test]
async fn an_unrepresentable_cutoff_retains_everything_without_opening_a_database() {
    let pool = PgPoolOptions::new()
        .acquire_timeout(std::time::Duration::from_millis(10))
        .connect_lazy("postgres://test:test@127.0.0.1:1/unreachable")
        .unwrap();
    let result = prune(&pool, 106751991167300, datetime!(2026-10-31 12:30 UTC)).await;
    pool.close().await;
    assert!(
        result.is_ok(),
        "an unrepresentable old cutoff must never prune: {result:?}"
    );
}
