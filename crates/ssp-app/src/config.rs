use std::net::SocketAddr;
use std::path::PathBuf;

pub const DEFAULT_HTTP_ADDR: &str = "0.0.0.0:47450";
pub const DEFAULT_HOME: &str = "/app";
pub const REQUIRED: [&str; 3] = ["SSP_DATABASE_URL", "SSP_ARCHIVE_DIR", "SSP_APP_DATA_DIR"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub http_addr: SocketAddr,
    pub ui_dir: PathBuf,
    pub database_url: Option<String>,
    pub missing: Vec<&'static str>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("SSP_HTTP_ADDR is not an address: {0}")]
    BadAddress(String),
}

impl AppConfig {
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let get = |name: &str| {
            lookup(name)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        let http_addr_text = get("SSP_HTTP_ADDR").unwrap_or_else(|| DEFAULT_HTTP_ADDR.to_string());
        let http_addr = http_addr_text
            .parse()
            .map_err(|_| ConfigError::BadAddress(http_addr_text.clone()))?;
        let home = PathBuf::from(get("SSP_HOME").unwrap_or_else(|| DEFAULT_HOME.to_string()));
        let missing = REQUIRED
            .into_iter()
            .filter(|name| get(name).is_none())
            .collect();
        Ok(Self {
            http_addr,
            ui_dir: home.join("ui").join("dist"),
            database_url: get("SSP_DATABASE_URL"),
            missing,
        })
    }

    pub fn is_complete(&self) -> bool {
        self.missing.is_empty()
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/config.rs"]
mod tests;
