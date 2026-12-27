use crate::config::Secret;
use crate::live::code::Seed;
use reqwest::Url;
use std::path::PathBuf;

pub const TICKER_URL: &str = "wss://ws.kite.trade";
pub const LISTS_URL: &str = "https://api.kite.trade/instruments";

const TOKEN_HOSTS: &str = ".beonedge.in";
const TOKEN_PATH: &str = "/api/v1/token";
const TOKEN_URL: &str = "SSP_LIVE_TOKEN_URL";
const ACCESS_ID: &str = "SSP_LIVE_TOKEN_CF_CLIENT_ID";
const ACCESS_SECRET: &str = "SSP_LIVE_TOKEN_CF_CLIENT_SECRET";
const TOTP_SEED: &str = "SSP_LIVE_TOKEN_TOTP_SEED";
const API_KEY: &str = "SSP_LIVE_KITE_API_KEY";
const USER_ID: &str = "SSP_LIVE_KITE_USER_ID";
const INSTRUMENTS: &str = "SSP_INSTRUMENTS_DIR";

pub const NAMES: [&str; 7] = [
    TOKEN_URL,
    ACCESS_ID,
    ACCESS_SECRET,
    TOTP_SEED,
    API_KEY,
    USER_ID,
    INSTRUMENTS,
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveSettings {
    pub token_url: Secret,
    pub access_id: Secret,
    pub access_secret: Secret,
    pub seed: Seed,
    pub api_key: Secret,
    pub user_id: Secret,
    pub instruments: PathBuf,
    pub ticker_url: String,
    pub lists_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unusable {
    pub name: &'static str,
    pub why: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LiveSetup {
    Off {
        missing: Vec<&'static str>,
        unusable: Vec<Unusable>,
    },
    On(Box<LiveSettings>),
}

fn token_url(text: &str) -> Result<Secret, &'static str> {
    let url = Url::parse(text).map_err(|_| "it is not an address")?;
    let is_plain = url.username().is_empty()
        && url.password().is_none()
        && url.query().is_none()
        && url.fragment().is_none();
    let is_ours = url
        .host_str()
        .is_some_and(|host| host.ends_with(TOKEN_HOSTS));
    match url.scheme() {
        "https" if !is_plain => Err("it holds more than a host and a path"),
        "https" if !is_ours => Err("its host does not end in .beonedge.in"),
        "https" if url.port().is_some() => Err("it names a port of its own"),
        "https" if url.path() != TOKEN_PATH => Err("its path is not /api/v1/token"),
        "https" => Ok(Secret(text.to_string())),
        _ => Err("it does not begin with https://"),
    }
}

fn header(text: String) -> Result<Secret, &'static str> {
    match text.bytes().all(|byte| byte.is_ascii_graphic()) {
        true => Ok(Secret(text)),
        false => Err("it holds a character that no header may hold"),
    }
}

fn given<T>(name: &'static str, read: Result<T, &'static str>) -> Result<T, Unusable> {
    read.map_err(|why| Unusable { name, why })
}

impl LiveSetup {
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Self {
        let missing: Vec<_> = NAMES
            .into_iter()
            .filter(|name| get(name).is_none())
            .collect();
        if !missing.is_empty() {
            return Self::Off {
                missing,
                unusable: Vec::new(),
            };
        }
        let text = |name| get(name).unwrap_or_default();
        let url = given(TOKEN_URL, token_url(&text(TOKEN_URL)));
        let seed = given(TOTP_SEED, Seed::read(&text(TOTP_SEED)));
        let id = given(ACCESS_ID, header(text(ACCESS_ID)));
        let secret = given(ACCESS_SECRET, header(text(ACCESS_SECRET)));
        match (url, seed, id, secret) {
            (Ok(token_url), Ok(seed), Ok(access_id), Ok(access_secret)) => {
                Self::On(Box::new(LiveSettings {
                    token_url,
                    access_id,
                    access_secret,
                    seed,
                    api_key: Secret(text(API_KEY)),
                    user_id: Secret(text(USER_ID).to_uppercase()),
                    instruments: PathBuf::from(text(INSTRUMENTS)),
                    ticker_url: TICKER_URL.to_string(),
                    lists_url: LISTS_URL.to_string(),
                }))
            }
            (url, seed, id, secret) => Self::Off {
                missing,
                unusable: [url.err(), seed.err(), id.err(), secret.err()]
                    .into_iter()
                    .flatten()
                    .collect(),
            },
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/live/settings.rs"]
pub(crate) mod tests;
