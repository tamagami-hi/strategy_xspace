use crate::db::TestDatabase;
use sqlx::{Connection, PgConnection};
async fn exists(name: &str) -> bool {
    let url = std::env::var("SSP_TEST_DATABASE_URL").unwrap();
    let mut connection = PgConnection::connect(&url).await.unwrap();
    let found = sqlx::query_scalar("select exists (select 1 from pg_database where datname = $1)")
        .bind(name)
        .fetch_one(&mut connection)
        .await
        .unwrap();
    connection.close().await.unwrap();
    found
}
#[tokio::test]
async fn a_test_that_fails_before_its_drop_still_drops_its_database() {
    let (database, pool) = TestDatabase::migrated().await;
    let name = database.name().to_string();
    assert!(exists(&name).await, "{name} was not made");
    let failed = tokio::spawn(async move {
        let _held = (database, pool);
        panic!("this task fails on purpose, before it drops its database");
    })
    .await;
    assert!(failed.is_err_and(|error| error.is_panic()));
    assert!(!exists(&name).await, "{name} was left behind");
}
