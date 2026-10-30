use crate::app::{ADMIN_EMAIL, ADMIN_PASSWORD, ADMIN_USERNAME, START, base_vars};
use crate::db::TestDatabase;
use crate::keys::Jwks;
use ssp_app::auth::password;
use ssp_app::auth::seed::{Seeded, seed_admin};
use ssp_app::config::{AdminSeed, AppConfig, Secret};
use tokio::net::TcpListener;

fn seed(password: &str) -> AdminSeed {
    AdminSeed {
        username: Some(ADMIN_USERNAME.to_string()),
        password: Some(Secret(password.to_string())),
        email: Some(ADMIN_EMAIL.to_string()),
    }
}

async fn admins(pool: &sqlx::PgPool) -> Vec<(String, String, String, bool, String)> {
    sqlx::query_as(
        "select username, email, role, must_change_password, password_hash from users order by id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn the_first_start_seeds_the_admin_from_the_environment() {
    let (database, pool) = TestDatabase::migrated().await;
    assert_eq!(
        seed_admin(&pool, &seed(ADMIN_PASSWORD), START)
            .await
            .unwrap(),
        Seeded::Created
    );
    let rows = admins(&pool).await;
    assert_eq!(rows.len(), 1);
    let (username, email, role, must_change, hash) = &rows[0];
    assert_eq!(
        (
            username.as_str(),
            email.as_str(),
            role.as_str(),
            *must_change
        ),
        (ADMIN_USERNAME, ADMIN_EMAIL, "admin", false)
    );
    assert!(
        hash.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
        "{hash}"
    );
    assert!(password::verify(ADMIN_PASSWORD, hash));
    let audited: Vec<String> = sqlx::query_scalar("select action from audit_events")
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(audited, ["admin_seeded"]);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_second_start_with_a_changed_password_changes_nothing() {
    let (database, pool) = TestDatabase::migrated().await;
    seed_admin(&pool, &seed(ADMIN_PASSWORD), START)
        .await
        .unwrap();
    let before = admins(&pool).await;
    let again = seed_admin(&pool, &seed("another admin password"), START)
        .await
        .unwrap();
    assert_eq!(
        again,
        Seeded::Existing {
            variables_ignored: true
        }
    );
    assert_eq!(admins(&pool).await, before);
    let unset = seed_admin(&pool, &AdminSeed::default(), START)
        .await
        .unwrap();
    assert_eq!(
        unset,
        Seeded::Existing {
            variables_ignored: false
        }
    );
    database.drop(Some(pool)).await;
}

async fn start_refused(changes: &[(&'static str, Option<&str>)]) -> String {
    let database = TestDatabase::empty().await;
    let jwks = Jwks::start().await;
    let data = tempfile::tempdir().unwrap();
    let mut vars = base_vars(&database.url, &jwks, data.path().to_str().unwrap());
    for (name, value) in changes {
        match value {
            Some(value) => vars.insert(name, value.to_string()),
            None => vars.remove(name),
        };
    }
    let config = AppConfig::from_lookup(|name| vars.get(name).cloned()).unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let started = ssp_app::run(config, listener, std::future::pending());
    let error = tokio::time::timeout(std::time::Duration::from_secs(10), started)
        .await
        .expect("ssp-app started instead of refusing")
        .unwrap_err()
        .to_string();
    let pool = sqlx::postgres::PgPoolOptions::new()
        .connect(&database.url)
        .await
        .unwrap();
    let users: i64 = sqlx::query_scalar("select count(*) from users")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(users, 0);
    database.drop(Some(pool)).await;
    error
}

#[tokio::test]
async fn a_missing_admin_variable_on_the_first_start_refuses_to_start() {
    let error = start_refused(&[("SSP_ADMIN_PASSWORD", None), ("SSP_ADMIN_EMAIL", None)]).await;
    assert_eq!(
        error,
        "no admin account exists, and SSP_ADMIN_PASSWORD, SSP_ADMIN_EMAIL must be set to seed it"
    );
}

#[tokio::test]
async fn a_short_admin_password_or_a_malformed_email_refuses_to_start() {
    let short = start_refused(&[("SSP_ADMIN_PASSWORD", Some("too short"))]).await;
    assert_eq!(
        short,
        "SSP_ADMIN_PASSWORD is refused: a password needs at least 12 characters"
    );
    let email = start_refused(&[("SSP_ADMIN_EMAIL", Some("not-an-email"))]).await;
    assert_eq!(email, "SSP_ADMIN_EMAIL is not an email address");
}
