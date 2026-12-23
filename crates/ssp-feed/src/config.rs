use std::net::SocketAddr;
use std::path::PathBuf;

pub const DEFAULT_BIND: &str = "0.0.0.0:47451";
pub const REQUIRED: [&str; 2] = ["SSP_ARCHIVE_DIR", "SSP_FEED_DATABASE_URL"];
pub const ACCESS_REQUIRED: [&str; 2] = ["SSP_ACCESS_TEAM_DOMAIN", "SSP_FEED_ACCESS_AUD"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessSettings {
    pub team_domain: String,
    pub audience: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccessMode {
    Required(Option<AccessSettings>),
    Development(Option<String>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedConfig {
    pub bind: SocketAddr,
    pub missing: Vec<&'static str>,
    pub access: AccessMode,
    pub archive: Option<PathBuf>,
    pub cache: Option<PathBuf>,
    pub database_url: Option<String>,
    pub candles: Option<PathBuf>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("SSP_FEED_BIND is not an address: {0}")]
    BadBind(String),
    #[error("SSP_REQUIRE_ACCESS is neither true nor false: {0}")]
    BadSwitch(String),
    #[error("SSP_REQUIRE_ACCESS=false needs a loopback SSP_FEED_BIND, not {0}")]
    AccessOffOffLoopback(SocketAddr),
}

impl FeedConfig {
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let get = |name: &str| {
            lookup(name)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        let bind_text = get("SSP_FEED_BIND").unwrap_or_else(|| DEFAULT_BIND.to_string());
        let bind: SocketAddr = bind_text
            .parse()
            .map_err(|_| ConfigError::BadBind(bind_text.clone()))?;
        let mut missing: Vec<&'static str> = REQUIRED
            .into_iter()
            .filter(|name| get(name).is_none())
            .collect();
        let required = match get("SSP_REQUIRE_ACCESS").as_deref() {
            None | Some("true") => true,
            Some("false") => false,
            Some(other) => return Err(ConfigError::BadSwitch(other.to_string())),
        };
        let access = if required {
            missing.extend(
                ACCESS_REQUIRED
                    .into_iter()
                    .filter(|name| get(name).is_none()),
            );
            let settings = get("SSP_ACCESS_TEAM_DOMAIN")
                .zip(get("SSP_FEED_ACCESS_AUD"))
                .map(|(team_domain, audience)| AccessSettings {
                    team_domain,
                    audience,
                });
            AccessMode::Required(settings)
        } else if bind.ip().is_loopback() {
            AccessMode::Development(get("SSP_DEV_ACCESS_EMAIL"))
        } else {
            return Err(ConfigError::AccessOffOffLoopback(bind));
        };
        Ok(Self {
            bind,
            missing,
            access,
            archive: get("SSP_ARCHIVE_DIR").map(PathBuf::from),
            cache: get("SSP_CACHE_DIR").map(PathBuf::from),
            database_url: get("SSP_FEED_DATABASE_URL"),
            candles: get("SSP_CANDLES_DIR").map(PathBuf::from),
        })
    }

    pub fn is_complete(&self) -> bool {
        self.missing.is_empty()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/config.rs"]
mod tests;
