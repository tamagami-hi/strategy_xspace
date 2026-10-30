use crate::auth::password::{self, PasswordProblem};
use crate::auth::rules::valid_email;
use crate::config::AppConfig;
use crate::db::audit::{self, AuditEvent};
use crate::db::sessions;
use crate::db::users::{self, UserRow};
use rustix::termios::{LocalModes, OptionalActions, tcgetattr, tcsetattr};
use serde_json::json;
use sqlx::PgPool;
use std::io::{self, BufRead, IsTerminal, Write};
use time::OffsetDateTime;

pub const DONE: u8 = 0;
pub const REFUSED: u8 = 1;

#[derive(Debug, thiserror::Error)]
pub enum ConsoleError {
    #[error("SSP_DATABASE_URL is unset")]
    NoDatabase,
    #[error("no admin account exists")]
    NoAdmin,
    #[error("no password was entered")]
    NoPassword,
    #[error("the two entries differ")]
    Mismatch,
    #[error("{0}")]
    Rule(PasswordProblem),
    #[error("{0} is not an email address")]
    BadEmail(String),
    #[error("{0} is another account's")]
    EmailTaken(String),
    #[error(transparent)]
    Io(#[from] io::Error),
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

impl From<sqlx::Error> for ConsoleError {
    fn from(error: sqlx::Error) -> Self {
        Self::Other(error.into())
    }
}

pub fn run_reset_password(input: &mut impl BufRead) -> u8 {
    finish(block_on(async {
        let pool = connect().await?;
        let admin = admin(&pool).await?;
        let first = prompt(&format!("New password for {}: ", admin.username), input)?;
        let second = prompt("Repeat it: ", input)?;
        let revoked =
            reset_password(&pool, &admin, &first, &second, OffsetDateTime::now_utc()).await?;
        Ok(format!(
            "the admin's password is reset and its {revoked} session revoked"
        ))
    }))
}

pub fn run_set_email(email: &str) -> u8 {
    finish(block_on(async {
        let pool = connect().await?;
        let admin = admin(&pool).await?;
        let (email, revoked) = set_email(&pool, &admin, email, OffsetDateTime::now_utc()).await?;
        Ok(format!(
            "the admin is bound to {email} and its {revoked} session revoked"
        ))
    }))
}

pub async fn reset_password(
    pool: &PgPool,
    admin: &UserRow,
    first: &str,
    second: &str,
    now: OffsetDateTime,
) -> Result<u64, ConsoleError> {
    if first.is_empty() {
        return Err(ConsoleError::NoPassword);
    }
    if first != second {
        return Err(ConsoleError::Mismatch);
    }
    password::check_rule(first, &admin.username, &admin.email).map_err(ConsoleError::Rule)?;
    let secret = first.to_string();
    let hash = tokio::task::spawn_blocking(move || password::hash(&secret))
        .await
        .map_err(anyhow::Error::from)?;
    let mut transaction = pool.begin().await?;
    users::set_password(&mut transaction, admin.id, &hash, false, now).await?;
    let revoked = sessions::revoke_all_but(&mut transaction, admin.id, None, now).await?;
    audit::record(
        &mut transaction,
        &event(admin, "admin_cli_reset_password", None),
        now,
    )
    .await?;
    transaction.commit().await?;
    Ok(revoked)
}

pub async fn set_email(
    pool: &PgPool,
    admin: &UserRow,
    email: &str,
    now: OffsetDateTime,
) -> Result<(String, u64), ConsoleError> {
    let email = email.trim().to_lowercase();
    if !valid_email(&email) {
        return Err(ConsoleError::BadEmail(email));
    }
    let mut transaction = pool.begin().await?;
    match users::set_email(&mut transaction, admin.id, &email, now).await {
        Err(sqlx::Error::Database(error)) if error.is_unique_violation() => {
            return Err(ConsoleError::EmailTaken(email));
        }
        other => other?,
    }
    let revoked = sessions::revoke_all_but(&mut transaction, admin.id, None, now).await?;
    let detail = json!({ "email": email });
    audit::record(
        &mut transaction,
        &event(admin, "admin_cli_set_email", Some(detail)),
        now,
    )
    .await?;
    transaction.commit().await?;
    Ok((email, revoked))
}

fn event<'a>(
    admin: &'a UserRow,
    action: &'a str,
    detail: Option<serde_json::Value>,
) -> AuditEvent<'a> {
    AuditEvent {
        action,
        target_kind: Some("user"),
        target_id: Some(admin.id.to_string()),
        detail,
        ..AuditEvent::default()
    }
}

async fn connect() -> Result<PgPool, ConsoleError> {
    let config =
        AppConfig::from_lookup(|name| std::env::var(name).ok()).map_err(anyhow::Error::from)?;
    let url = config.database_url.ok_or(ConsoleError::NoDatabase)?;
    Ok(crate::db::connect_and_migrate(&url).await?)
}

async fn admin(pool: &PgPool) -> Result<UserRow, ConsoleError> {
    users::the_admin(pool).await?.ok_or(ConsoleError::NoAdmin)
}

fn prompt(text: &str, input: &mut impl BufRead) -> Result<String, ConsoleError> {
    let mut stderr = io::stderr();
    write!(stderr, "{text}")?;
    stderr.flush()?;
    let stdin = io::stdin();
    let terminal = stdin.is_terminal();
    let echoing = if terminal {
        let mut modes = tcgetattr(&stdin).map_err(io::Error::from)?;
        let original = modes.clone();
        modes.local_modes.remove(LocalModes::ECHO);
        tcsetattr(&stdin, OptionalActions::Now, &modes).map_err(io::Error::from)?;
        Some(original)
    } else {
        None
    };
    let mut line = String::new();
    let read = input.read_line(&mut line);
    if let Some(original) = echoing {
        tcsetattr(&stdin, OptionalActions::Now, &original).map_err(io::Error::from)?;
        writeln!(stderr)?;
    }
    read?;
    Ok(line.trim_end_matches(['\r', '\n']).to_string())
}

fn block_on(
    work: impl Future<Output = Result<String, ConsoleError>>,
) -> Result<String, ConsoleError> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(work)
}

fn finish(outcome: Result<String, ConsoleError>) -> u8 {
    match outcome {
        Ok(done) => {
            println!("{done}");
            DONE
        }
        Err(error) => {
            eprintln!("ssp-app: {error}");
            REFUSED
        }
    }
}
