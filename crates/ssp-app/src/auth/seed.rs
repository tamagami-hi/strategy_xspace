use crate::auth::password;
use crate::auth::rules::{valid_email, valid_username};
use crate::config::AdminSeed;
use crate::db::audit::{self, AuditEvent};
use crate::db::users::{self, ADMIN, NewUser};
use anyhow::bail;
use sqlx::PgPool;
use time::OffsetDateTime;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seeded {
    Created,
    Existing { variables_ignored: bool },
}

pub async fn seed_admin(
    pool: &PgPool,
    seed: &AdminSeed,
    now: OffsetDateTime,
) -> anyhow::Result<Seeded> {
    let any_set = seed.username.is_some() || seed.password.is_some() || seed.email.is_some();
    if users::admin_exists(pool).await? {
        return Ok(Seeded::Existing {
            variables_ignored: any_set,
        });
    }
    let (Some(username), Some(password), Some(email)) =
        (&seed.username, &seed.password, &seed.email)
    else {
        let missing: Vec<&str> = [
            ("SSP_ADMIN_USERNAME", seed.username.is_none()),
            ("SSP_ADMIN_PASSWORD", seed.password.is_none()),
            ("SSP_ADMIN_EMAIL", seed.email.is_none()),
        ]
        .into_iter()
        .filter_map(|(name, absent)| absent.then_some(name))
        .collect();
        bail!(
            "no admin account exists, and {} must be set to seed it",
            missing.join(", ")
        );
    };
    let username = username.to_lowercase();
    let email = email.to_lowercase();
    if !valid_username(&username) {
        bail!("SSP_ADMIN_USERNAME is not a username: 3 to 32 of a-z, 0-9, '.', '_' and '-'");
    }
    if !valid_email(&email) {
        bail!("SSP_ADMIN_EMAIL is not an email address");
    }
    if let Err(problem) = password::check_rule(&password.0, &username, &email) {
        bail!("SSP_ADMIN_PASSWORD is refused: {problem}");
    }
    let secret = password.0.clone();
    let hash = tokio::task::spawn_blocking(move || password::hash(&secret)).await?;
    let mut transaction = pool.begin().await?;
    let admin = users::insert(
        &mut transaction,
        &NewUser {
            username: &username,
            email: &email,
            role: ADMIN,
            password_hash: &hash,
            must_change_password: false,
        },
        now,
    )
    .await?;
    let event = AuditEvent {
        actor_username: Some(&admin.username),
        actor_id: Some(admin.id),
        action: "admin_seeded",
        target_kind: Some("user"),
        target_id: Some(admin.id.to_string()),
        ..AuditEvent::default()
    };
    audit::record(&mut transaction, &event, now).await?;
    transaction.commit().await?;
    Ok(Seeded::Created)
}
