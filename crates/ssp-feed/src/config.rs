use std::net::SocketAddr;

pub const DEFAULT_BIND: &str = "0.0.0.0:47451";
pub const REQUIRED: [&str; 2] = ["SSP_ARCHIVE_DIR", "SSP_FEED_DATABASE_URL"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeedConfig {
    pub bind: SocketAddr,
    pub missing: Vec<&'static str>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("SSP_FEED_BIND is not an address: {0}")]
    BadBind(String),
}

impl FeedConfig {
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let get = |name: &str| {
            lookup(name)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        let bind_text = get("SSP_FEED_BIND").unwrap_or_else(|| DEFAULT_BIND.to_string());
        let bind = bind_text
            .parse()
            .map_err(|_| ConfigError::BadBind(bind_text.clone()))?;
        let missing = REQUIRED
            .into_iter()
            .filter(|name| get(name).is_none())
            .collect();
        Ok(Self { bind, missing })
    }

    pub fn is_complete(&self) -> bool {
        self.missing.is_empty()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/config.rs"]
mod tests;
