use crate::app::{TestApp, feed_url};
use crate::db::{TestDatabase, drop_role};
use sqlx::{AssertSqlSafe, Connection, PgConnection, PgPool};
use ssp_app::config::Secret;
use ssp_app::db::feed_role::{FeedLogin, FeedRoleError, Made, TABLES, ensure};
use uuid::Uuid;

const PASSWORD: &str = "the feed's first password";

fn role_name() -> String {
    format!("ssp_feed_{}", Uuid::now_v7().simple())
}

async fn connect_as(url: &str) -> Result<PgConnection, sqlx::Error> {
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    loop {
        match PgConnection::connect(url).await {
            Err(error) if no_slot(&error) && tokio::time::Instant::now() < deadline => {
                tokio::time::sleep(std::time::Duration::from_millis(100)).await;
            }
            connected => return connected,
        }
    }
}

fn no_slot(error: &sqlx::Error) -> bool {
    error
        .as_database_error()
        .and_then(|error| error.code())
        .is_some_and(|code| code == "53300")
}

fn login(role: &str, password: &str) -> FeedLogin {
    FeedLogin {
        role: role.to_string(),
        password: Secret(password.to_string()),
    }
}

async fn refused(connection: &mut PgConnection, statement: String) -> Option<String> {
    match sqlx::query(AssertSqlSafe(statement))
        .execute(connection)
        .await
    {
        Ok(_) => None,
        Err(error) => error
            .as_database_error()
            .and_then(|error| error.code())
            .map(|code| code.into_owned()),
    }
}

async fn other_tables(pool: &PgPool) -> Vec<String> {
    let mut names: Vec<String> = sqlx::query_scalar(
        "select table_name::text from information_schema.tables \
         where table_schema = 'public' order by table_name",
    )
    .fetch_all(pool)
    .await
    .unwrap();
    names.retain(|name| !TABLES.contains(&name.as_str()));
    names
}

#[tokio::test]
async fn as_the_feeds_role_the_four_tables_read_and_every_other_table_and_every_write_is_refused() {
    let role = role_name();
    let app = TestApp::start_with_feed(&role, PASSWORD).await;
    let mut feed = connect_as(&feed_url(app.database_url(), &role, PASSWORD))
        .await
        .unwrap();
    for table in TABLES {
        let read = format!("select count(*) from {table}");
        assert_eq!(refused(&mut feed, read).await, None, "reading {table}");
    }
    let scans = "select count(*) from source_days".to_string();
    assert_eq!(refused(&mut feed, scans).await, None, "reading source_days");
    let others = other_tables(&app.pool).await;
    assert!(others.len() >= 20, "{others:?}");
    for table in &others {
        let read = format!("select 1 from {table} limit 1");
        assert_eq!(
            refused(&mut feed, read).await.as_deref(),
            Some("42501"),
            "reading {table}"
        );
    }
    for write in [
        "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at) \
         values ('2026-01-01', 1, '00000000-0000-0000-0000-000000000000', now())",
        "insert into source_days (date, source, kind, state, scanned_at) \
         values ('2026-01-01', 'INDICES/NIFTY', 'archive_chain', 'accepted', now())",
        "update market_sessions set note = 'changed'",
        "delete from lot_sizes",
        "truncate charge_rates",
        "create table feed_owned (x int)",
    ] {
        let code = refused(&mut feed, write.to_string()).await;
        assert_eq!(code.as_deref(), Some("42501"), "{write}");
    }
    feed.close().await.unwrap();
    app.stop().await;
    drop_role(&role).await;
}

#[tokio::test]
async fn a_second_start_sets_the_new_password_and_keeps_only_the_four_grants() {
    let role = role_name();
    let (database, pool) = TestDatabase::migrated().await;
    assert_eq!(
        ensure(&pool, &login(&role, PASSWORD)).await.unwrap(),
        Made::Created
    );
    let grant = format!("grant select on users to {role}");
    sqlx::query(AssertSqlSafe(grant))
        .execute(&pool)
        .await
        .unwrap();
    let next = "the feed's next password";
    assert_eq!(
        ensure(&pool, &login(&role, next)).await.unwrap(),
        Made::Updated
    );
    let old = connect_as(&feed_url(&database.url, &role, PASSWORD)).await;
    assert!(old.is_err(), "the old password still signs in");
    let mut feed = connect_as(&feed_url(&database.url, &role, next))
        .await
        .unwrap();
    let code = refused(&mut feed, "select 1 from users".to_string()).await;
    assert_eq!(code.as_deref(), Some("42501"));
    feed.close().await.unwrap();
    database.drop(Some(pool)).await;
    drop_role(&role).await;
}

#[tokio::test]
async fn the_owner_role_or_a_superuser_is_refused_and_left_as_it_is() {
    let (database, pool) = TestDatabase::migrated().await;
    let owner: String = sqlx::query_scalar("select current_user::text")
        .fetch_one(&pool)
        .await
        .unwrap();
    let refusal = ensure(&pool, &login(&owner, PASSWORD)).await;
    assert!(
        matches!(&refusal, Err(FeedRoleError::Owner(name)) if *name == owner),
        "{refusal:?}"
    );
    let superuser = role_name();
    let create = format!("create role {superuser} superuser login password 'unchanged password'");
    sqlx::query(AssertSqlSafe(create))
        .execute(&pool)
        .await
        .unwrap();
    let refusal = ensure(&pool, &login(&superuser, PASSWORD)).await;
    let message = refusal.as_ref().map_err(ToString::to_string).err();
    let expected = format!("SSP_FEED_DATABASE_URL names {superuser}, a superuser");
    assert_eq!(message, Some(expected));
    let still = connect_as(&feed_url(&database.url, &superuser, "unchanged password")).await;
    assert!(still.is_ok(), "the superuser's password was changed");
    still.unwrap().close().await.unwrap();
    database.drop(Some(pool)).await;
    drop_role(&superuser).await;
}
