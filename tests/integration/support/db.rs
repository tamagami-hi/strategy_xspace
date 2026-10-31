use sqlx::postgres::PgPoolOptions;
use sqlx::{AssertSqlSafe, Connection, Executor, PgConnection, PgPool};
use std::time::Duration;

const CLOSE_WAIT: Duration = Duration::from_secs(10);
const SLOTS: i32 = 6;
const SLOT_CLASS: i32 = 0x5353_5054;
const SLOT_WAIT: Duration = Duration::from_millis(250);

pub struct TestDatabase {
    pub url: String,
    name: String,
    maintenance: Option<PgConnection>,
    dropped: bool,
}

fn maintenance_url() -> String {
    std::env::var("SSP_TEST_DATABASE_URL").unwrap_or_else(|_| {
        panic!(
            "SSP_TEST_DATABASE_URL is unset: the integration tests need a Postgres; \
             start the throwaway one README.md's Getting started names"
        )
    })
}

async fn holds_a_slot(connection: &mut PgConnection) -> bool {
    for slot in 0..SLOTS {
        let taken = sqlx::query_scalar("select pg_try_advisory_lock($1, $2)")
            .bind(SLOT_CLASS)
            .bind(slot)
            .fetch_one(&mut *connection)
            .await;
        if taken.unwrap_or(false) {
            return true;
        }
    }
    false
}

async fn take_slot(url: &str) -> PgConnection {
    loop {
        if let Ok(mut connection) = PgConnection::connect(url).await {
            if holds_a_slot(&mut connection).await {
                return connection;
            }
            connection.close().await.ok();
        }
        tokio::time::sleep(SLOT_WAIT).await;
    }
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

fn drop_left_behind(name: &str) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| error.to_string())?;
    runtime
        .block_on(async {
            let mut connection = PgConnection::connect(&maintenance_url()).await?;
            connection
                .execute(AssertSqlSafe(format!(
                    "drop database if exists {name} with (force)"
                )))
                .await?;
            connection.close().await
        })
        .map_err(|error| error.to_string())
}

impl TestDatabase {
    pub async fn empty() -> Self {
        let maintenance_url = maintenance_url();
        let mut maintenance = take_slot(&maintenance_url).await;
        let name = format!("ssp_test_{}", uuid::Uuid::now_v7().simple());
        maintenance
            .execute(AssertSqlSafe(format!("create database {name}")))
            .await
            .unwrap();
        let (server, _) = maintenance_url.rsplit_once('/').unwrap();
        Self {
            url: format!("{server}/{name}"),
            name,
            maintenance: Some(maintenance),
            dropped: false,
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub async fn migrated() -> (Self, PgPool) {
        let database = Self::empty().await;
        let pool = ssp_app::db::connect_and_migrate(&database.url)
            .await
            .unwrap();
        (database, pool)
    }

    pub async fn drop(mut self, pool: Option<PgPool>) {
        let closed = match pool {
            Some(pool) => tokio::time::timeout(CLOSE_WAIT, pool.close()).await.is_ok(),
            None => true,
        };
        let mut maintenance = self.maintenance.take().unwrap();
        maintenance
            .execute(AssertSqlSafe(format!(
                "drop database {} with (force)",
                self.name
            )))
            .await
            .unwrap();
        self.dropped = true;
        maintenance.close().await.unwrap();
        assert!(
            closed,
            "the test's pool still lent a connection {CLOSE_WAIT:?} after the test ended: \
             a listener or a task still holds one"
        );
    }
}

impl Drop for TestDatabase {
    fn drop(&mut self) {
        if self.dropped {
            return;
        }
        let name = self.name.clone();
        let outcome = std::thread::spawn(move || drop_left_behind(&name)).join();
        match outcome {
            Ok(Ok(())) => {}
            Ok(Err(error)) => eprintln!("{} was left behind: {error}", self.name),
            Err(_) => eprintln!("{} was left behind: dropping it panicked", self.name),
        }
    }
}
