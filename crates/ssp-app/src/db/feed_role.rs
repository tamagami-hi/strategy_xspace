use crate::auth::token::random_bytes;
use crate::config::Secret;
use aws_lc_rs::{digest, hmac, pbkdf2};
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sqlx::{AssertSqlSafe, ConnectOptions, Connection, PgConnection, PgPool};
use std::num::NonZeroU32;

pub const TABLES: [&str; 6] = [
    "risk_free_rates",
    "market_sessions",
    "lot_sizes",
    "charge_rates",
    "special_sessions",
    "source_days",
];

pub const SCRAM_ITERATIONS: u32 = 4096;
pub const SALT_BYTES: usize = 16;
pub const NAME_BYTES: usize = 63;
const SHA256_BYTES: usize = 32;
const ROUNDS: NonZeroU32 = NonZeroU32::new(SCRAM_ITERATIONS).expect("4096 rounds");

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedLogin {
    pub role: String,
    pub password: Secret,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Made {
    Created,
    Updated,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum FeedUrlError {
    #[error("SSP_FEED_DATABASE_URL is not a postgres:// URL")]
    Scheme,
    #[error("SSP_FEED_DATABASE_URL names no user")]
    NoUser,
    #[error("SSP_FEED_DATABASE_URL names no password")]
    NoPassword,
    #[error("SSP_FEED_DATABASE_URL's {0} is not percent-encoded UTF-8")]
    Encoding(&'static str),
    #[error("SSP_FEED_DATABASE_URL's password must be printable ASCII, which SCRAM reads as it is")]
    NotAscii,
    #[error("SSP_FEED_DATABASE_URL's user is longer than the 63 bytes of a Postgres name")]
    LongUser,
}

#[derive(Debug, thiserror::Error)]
pub enum FeedRoleError {
    #[error("SSP_FEED_DATABASE_URL names {0}, the database's owner role")]
    Owner(String),
    #[error("SSP_FEED_DATABASE_URL names {0}, a superuser")]
    Superuser(String),
    #[error(transparent)]
    Database(#[from] sqlx::Error),
}

pub fn parse_login(url: &str) -> Result<FeedLogin, FeedUrlError> {
    let rest = url
        .strip_prefix("postgres://")
        .or_else(|| url.strip_prefix("postgresql://"))
        .ok_or(FeedUrlError::Scheme)?;
    let authority = rest.split(['/', '?']).next().unwrap_or_default();
    let (userinfo, _) = authority.rsplit_once('@').ok_or(FeedUrlError::NoUser)?;
    let (user, password) = userinfo.split_once(':').unwrap_or((userinfo, ""));
    let role = decode(user, "user")?;
    if role.is_empty() {
        return Err(FeedUrlError::NoUser);
    }
    if role.len() > NAME_BYTES {
        return Err(FeedUrlError::LongUser);
    }
    let password = decode(password, "password")?;
    if password.is_empty() {
        return Err(FeedUrlError::NoPassword);
    }
    if !password.bytes().all(|byte| (b' '..=b'~').contains(&byte)) {
        return Err(FeedUrlError::NotAscii);
    }
    Ok(FeedLogin {
        role,
        password: Secret(password),
    })
}

fn decode(text: &str, part: &'static str) -> Result<String, FeedUrlError> {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%' {
            let hex = bytes
                .get(index + 1..index + 3)
                .filter(|hex| hex.iter().all(u8::is_ascii_hexdigit))
                .and_then(|hex| u8::from_str_radix(std::str::from_utf8(hex).ok()?, 16).ok())
                .ok_or(FeedUrlError::Encoding(part))?;
            decoded.push(hex);
            index += 3;
        } else {
            decoded.push(bytes[index]);
            index += 1;
        }
    }
    String::from_utf8(decoded).map_err(|_| FeedUrlError::Encoding(part))
}

pub fn scram_verifier(password: &str, salt: &[u8; SALT_BYTES]) -> String {
    let mut salted = [0; SHA256_BYTES];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        ROUNDS,
        salt,
        password.as_bytes(),
        &mut salted,
    );
    let key = hmac::Key::new(hmac::HMAC_SHA256, &salted);
    let client = hmac::sign(&key, b"Client Key");
    let stored = digest::digest(&digest::SHA256, client.as_ref());
    let server = hmac::sign(&key, b"Server Key");
    format!(
        "SCRAM-SHA-256${SCRAM_ITERATIONS}:{}${}:{}",
        STANDARD.encode(salt),
        STANDARD.encode(stored),
        STANDARD.encode(server)
    )
}

pub async fn ensure(pool: &PgPool, login: &FeedLogin) -> Result<Made, FeedRoleError> {
    let options = pool
        .connect_options()
        .as_ref()
        .clone()
        .disable_statement_logging();
    let mut connection = PgConnection::connect_with(&options).await?;
    let owner: String = sqlx::query_scalar("select current_user::text")
        .fetch_one(&mut connection)
        .await?;
    if login.role == owner {
        return Err(FeedRoleError::Owner(login.role.clone()));
    }
    let superuser: Option<bool> =
        sqlx::query_scalar("select rolsuper from pg_roles where rolname = $1")
            .bind(&login.role)
            .fetch_optional(&mut connection)
            .await?;
    if superuser == Some(true) {
        return Err(FeedRoleError::Superuser(login.role.clone()));
    }
    let (made, statement) = match superuser {
        None => (
            Made::Created,
            "select format('create role %I login password %L', $1::text, $2::text)",
        ),
        Some(_) => (
            Made::Updated,
            "select format('alter role %I login password %L', $1::text, $2::text)",
        ),
    };
    let verifier = scram_verifier(&login.password.0, &random_bytes::<SALT_BYTES>());
    let mut statements = vec![
        sqlx::query_scalar::<_, String>(statement)
            .bind(&login.role)
            .bind(&verifier)
            .fetch_one(&mut connection)
            .await?,
    ];
    for template in [
        "select format('revoke all on all tables in schema public from %I', $1::text)",
        "select format('grant select on risk_free_rates, market_sessions, lot_sizes, \
         charge_rates, special_sessions, source_days to %I', $1::text)",
    ] {
        statements.push(
            sqlx::query_scalar(template)
                .bind(&login.role)
                .fetch_one(&mut connection)
                .await?,
        );
    }
    let mut transaction = connection.begin().await?;
    for statement in statements {
        sqlx::query(AssertSqlSafe(statement))
            .execute(&mut *transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(made)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/db/feed_role.rs"]
mod tests;
