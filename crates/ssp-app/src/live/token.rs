use crate::config::Secret;
use crate::live::code::next_step;
use crate::live::settings::LiveSettings;
use reqwest::header::{ACCEPT, ACCEPT_ENCODING, CONTENT_TYPE, HeaderValue};
use reqwest::redirect::Policy;
use reqwest::{Client, Response, StatusCode};
use serde::Deserialize;
use serde_json::json;
use std::time::Duration as Wait;
use time::{Duration, OffsetDateTime};

const CONNECT_WITHIN: Wait = Wait::from_secs(3);
const ANSWER_WITHIN: Wait = Wait::from_secs(10);
const MOST_ANSWER_BYTES: usize = 8 * 1024;
const MOST_TOKEN_BYTES: usize = 2048;
const BROKER: &str = "kite";
const AGENT: &str = concat!("ssp-app/", env!("CARGO_PKG_VERSION"));
const NO_TOKEN_YET: &str = "no_token_yet";
const CODE_USED: &str = "code_already_used";
const LOCKED: &str = "locked";
const KNOWN_ERRORS: [&str; 7] = [
    "bad_request",
    "unauthorized",
    CODE_USED,
    LOCKED,
    "rate_limited",
    NO_TOKEN_YET,
    "not_configured",
];
const BEYOND_WAITING: [&str; 3] = ["bad_request", "unauthorized", "not_configured"];
pub const EACH_MINUTE: Duration = Duration::minutes(1);
pub const SLOWLY: Duration = Duration::minutes(5);
pub const PAST_A_LOCK: Duration = Duration::minutes(11);
const BEHIND_THE_EDGE: [u16; 2] = [502, 504];
const OF_THE_EDGE: std::ops::RangeInclusive<u16> = 520..=530;
const LOST_TOGETHER: Duration = Duration::minutes(10);
const MOST_LOST_IN_HASTE: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("the token service has no token yet")]
    NotYet,
    #[error("the code had been used already")]
    CodeSpent,
    #[error("the token service refused: {error} (HTTP {status})")]
    Refused { status: u16, error: &'static str },
    #[error("the token service's answer cannot be read")]
    Unreadable,
    #[error("the token service answered for another account")]
    AnotherAccount,
    #[error("the token service was not reached")]
    Unreached,
    #[error("the token service was asked and did not answer in time")]
    Unanswered,
}

impl Refusal {
    pub fn name(&self) -> &'static str {
        match self {
            Self::NotYet => NO_TOKEN_YET,
            Self::CodeSpent => CODE_USED,
            Self::Refused { error, .. } => error,
            Self::Unreadable => "unreadable_answer",
            Self::AnotherAccount => "another_account",
            Self::Unreached | Self::Unanswered => "unreached",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    At(OffsetDateTime),
    Never,
}

#[derive(Debug)]
pub struct Asking {
    pace: Duration,
    lost: Vec<OffsetDateTime>,
}

impl Asking {
    pub fn each(pace: Duration) -> Self {
        Self {
            pace,
            lost: Vec::new(),
        }
    }

    fn after_a_lost_code(&mut self, now: OffsetDateTime) -> OffsetDateTime {
        self.lost.retain(|lost| now - *lost <= LOST_TOGETHER);
        self.lost.push(now);
        match self.lost.len() <= MOST_LOST_IN_HASTE {
            true => next_step(now),
            false => now + SLOWLY,
        }
    }

    pub fn after(&mut self, refusal: Refusal, now: OffsetDateTime) -> Next {
        match refusal {
            Refusal::NotYet | Refusal::Unreached => Next::At(now + self.pace),
            Refusal::CodeSpent | Refusal::Unanswered => Next::At(self.after_a_lost_code(now)),
            Refusal::Refused { error, .. } if BEYOND_WAITING.contains(&error) => Next::Never,
            Refusal::AnotherAccount => Next::Never,
            Refusal::Refused { error: LOCKED, .. } => Next::At(now + PAST_A_LOCK),
            Refusal::Refused { .. } | Refusal::Unreadable => Next::At(now + SLOWLY),
        }
    }
}

#[derive(Deserialize)]
struct Granted {
    broker: String,
    client_id: String,
    access_token: String,
}

#[derive(Deserialize)]
struct Told {
    error: String,
}

fn known(name: &str) -> &'static str {
    let held = KNOWN_ERRORS.into_iter().find(|known| *known == name);
    held.unwrap_or("unknown")
}

fn hidden(secret: &Secret) -> Result<HeaderValue, Refusal> {
    let mut value = HeaderValue::from_str(&secret.0).map_err(|_| Refusal::Unreached)?;
    value.set_sensitive(true);
    Ok(value)
}

fn never_made_or_unanswered(error: reqwest::Error) -> Refusal {
    match error.is_connect() {
        true => Refusal::Unreached,
        false => Refusal::Unanswered,
    }
}

async fn bounded(mut response: Response) -> Result<Vec<u8>, Refusal> {
    let mut held = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| Refusal::Unanswered)? {
        held.extend_from_slice(&chunk);
        if held.len() > MOST_ANSWER_BYTES {
            return Err(Refusal::Unreadable);
        }
    }
    Ok(held)
}

fn refused(status: StatusCode, body: &[u8]) -> Refusal {
    let told = serde_json::from_slice::<Told>(body);
    let error = told.map_or("unknown", |told| known(&told.error));
    let is_down = BEHIND_THE_EDGE.contains(&status.as_u16())
        || OF_THE_EDGE.contains(&status.as_u16())
        || (status == StatusCode::SERVICE_UNAVAILABLE && error == "unknown");
    match (status, error) {
        _ if is_down => Refusal::Unreached,
        (StatusCode::SERVICE_UNAVAILABLE, NO_TOKEN_YET) => Refusal::NotYet,
        (StatusCode::CONFLICT, CODE_USED) => Refusal::CodeSpent,
        _ => Refusal::Refused {
            status: status.as_u16(),
            error,
        },
    }
}

fn granted(settings: &LiveSettings, body: &[u8]) -> Result<Secret, Refusal> {
    let granted: Granted = serde_json::from_slice(body).map_err(|_| Refusal::Unreadable)?;
    if granted.broker != BROKER || granted.client_id.to_uppercase() != settings.user_id.0 {
        return Err(Refusal::AnotherAccount);
    }
    let token = granted.access_token.trim();
    match (1..=MOST_TOKEN_BYTES).contains(&token.len()) {
        true => Ok(Secret(token.to_string())),
        false => Err(Refusal::Unreadable),
    }
}

pub fn client() -> reqwest::Result<Client> {
    Client::builder()
        .redirect(Policy::none())
        .no_proxy()
        .user_agent(AGENT)
        .connect_timeout(CONNECT_WITHIN)
        .timeout(ANSWER_WITHIN)
        .build()
}

pub async fn ask(
    client: &Client,
    settings: &LiveSettings,
    now: OffsetDateTime,
) -> Result<Secret, Refusal> {
    let asked = json!({"client_id": settings.user_id.0, "totp": settings.seed.code_at(now)});
    let request = client
        .post(&settings.token_url.0)
        .header("CF-Access-Client-Id", hidden(&settings.access_id)?)
        .header("CF-Access-Client-Secret", hidden(&settings.access_secret)?)
        .header(CONTENT_TYPE, "application/json")
        .header(ACCEPT, "application/json")
        .header(ACCEPT_ENCODING, "identity")
        .body(asked.to_string());
    let response = request.send().await.map_err(never_made_or_unanswered)?;
    let status = response.status();
    let body = bounded(response).await?;
    match status {
        StatusCode::OK => granted(settings, &body),
        _ => Err(refused(status, &body)),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/token.rs"]
mod tests;
