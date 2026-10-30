use sqlx::postgres::PgPoolOptions;
use sqlx::{AssertSqlSafe, Executor, PgPool};
use std::time::Duration;

const CLOSE_WAIT: Duration = Duration::from_secs(10);

pub struct TestDatabase {
    pub url: String,
    name: String,
    maintenance: PgPool,
}

fn maintenance_url() -> String {
    std::env::var("SSP_TEST_DATABASE_URL").unwrap_or_else(|_| {
        panic!(
            "SSP_TEST_DATABASE_URL is unset: the integration tests need a Postgres; \
             start the throwaway one README.md's Getting started names"
        )
    })
}

pub async fn drop_role(name: &str) {
    let maintenance = PgPoolOptions::new()
        .max_connections(1)
        .connect(&maintenance_url())
        .await
        .unwrap();
    let statement: String = sqlx::query_scalar("select format('drop role if exists %I', $1::text)")
        .bind(name)
        .fetch_one(&maintenance)
        .await
        .unwrap();
    maintenance.execute(AssertSqlSafe(statement)).await.unwrap();
    maintenance.close().await;
}

impl TestDatabase {
    pub async fn empty() -> Self {
        let maintenance_url = maintenance_url();
        let maintenance = PgPoolOptions::new()
            .max_connections(1)
            .connect(&maintenance_url)
            .await
            .unwrap();
        let name = format!("ssp_test_{}", uuid::Uuid::now_v7().simple());
        maintenance
            .execute(AssertSqlSafe(format!("create database {name}")))
            .await
            .unwrap();
        let (server, _) = maintenance_url.rsplit_once('/').unwrap();
        Self {
            url: format!("{server}/{name}"),
            name,
            maintenance,
        }
    }

    pub async fn migrated() -> (Self, PgPool) {
        let database = Self::empty().await;
        let pool = ssp_app::db::connect_and_migrate(&database.url)
            .await
            .unwrap();
        (database, pool)
    }

    pub async fn drop(self, pool: Option<PgPool>) {
        let closed = match pool {
            Some(pool) => tokio::time::timeout(CLOSE_WAIT, pool.close()).await.is_ok(),
            None => true,
        };
        self.maintenance
            .execute(AssertSqlSafe(format!(
                "drop database {} with (force)",
                self.name
            )))
            .await
            .unwrap();
        self.maintenance.close().await;
        assert!(
            closed,
            "the test's pool still lent a connection {CLOSE_WAIT:?} after the test ended: \
             a listener or a task still holds one"
        );
    }
}
