pub mod resources;
pub(crate) mod told;

use crate::db::feed_role::{FeedLogin, FeedUrlError, parse_login};
use crate::live::settings::LiveSetup;
use std::fmt;
use std::net::SocketAddr;
use std::path::PathBuf;

pub const DEFAULT_HTTP_ADDR: &str = "0.0.0.0:47450";
pub const DEFAULT_HOME: &str = "/app";
pub const DEFAULT_SESSION_DAYS: i64 = 7;
pub const DEFAULT_AUDIT_DAYS: i64 = 365;
pub const DEFAULT_TRIALS_PER_SWEEP: i64 = 5000;
pub const DEFAULT_REPLAYS_PER_USER: i64 = 1;

pub const DEFAULT_LIMITS: Limits = Limits {
    jobs_per_user: 1,
    builder_jobs: 2,
    analysis_jobs: 2,
};

pub const REQUIRED: [&str; 3] = ["SSP_DATABASE_URL", "SSP_ARCHIVE_DIR", "SSP_APP_DATA_DIR"];
pub const ACCESS_REQUIRED: [&str; 2] = ["SSP_ACCESS_TEAM_DOMAIN", "SSP_ACCESS_AUD"];

#[derive(Clone, PartialEq, Eq)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Secret(…)")
    }
}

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

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AdminSeed {
    pub username: Option<String>,
    pub password: Option<Secret>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub jobs_per_user: i64,
    pub builder_jobs: i64,
    pub analysis_jobs: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppConfig {
    pub http_addr: SocketAddr,
    pub ui_dir: PathBuf,
    pub database_url: Option<String>,
    pub feed_login: Option<FeedLogin>,
    pub archive_dir: Option<PathBuf>,
    pub app_data_dir: Option<PathBuf>,
    pub span_dir: Option<PathBuf>,
    pub rates_dir: Option<PathBuf>,
    pub candles_dir: Option<PathBuf>,
    pub whatif_dir: Option<PathBuf>,
    pub lot_master_url: Option<String>,
    pub cache_dir: Option<PathBuf>,
    pub cache_budget_gib: Option<i64>,
    pub access: AccessMode,
    pub mcp_access: Option<AccessSettings>,
    pub dev_access_email_ignored: bool,
    pub admin: AdminSeed,
    pub session_days: i64,
    pub audit_days: i64,
    pub limits: Limits,
    pub replays_per_user: i64,
    pub trials_per_sweep: i64,
    pub live: LiveSetup,
    pub running_dir: Option<PathBuf>,
    pub missing: Vec<&'static str>,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("SSP_HTTP_ADDR is not an address: {0}")]
    BadAddress(String),
    #[error("SSP_REQUIRE_ACCESS is neither true nor false: {0}")]
    BadSwitch(String),
    #[error("SSP_REQUIRE_ACCESS=false needs a loopback SSP_HTTP_ADDR, not {0}")]
    AccessOffOffLoopback(SocketAddr),
    #[error("SSP_ACCESS_TEAM_DOMAIN must be https://<team>.cloudflareaccess.com: {0}")]
    BadTeamDomain(String),
    #[error("SSP_MCP_ACCESS_AUD equals SSP_ACCESS_AUD, so a person's sign-in would open /api/mcp")]
    SameAudience,
    #[error("SSP_SESSION_DAYS is not a whole number of days from 1: {0}")]
    BadSessionDays(String),
    #[error("SSP_CACHE_BUDGET_GIB is not a whole number of GiB: {0}")]
    BadCacheBudget(String),
    #[error("SSP_AUDIT_DAYS is not a representable whole number of days from 1: {0}")]
    BadAuditDays(String),
    #[error(transparent)]
    FeedUrl(#[from] FeedUrlError),
    #[error("{name} is not a whole number from 1: {value}")]
    BadLimit { name: &'static str, value: String },
    #[error("{name}={value} exceeds the measured resource allocation's maximum of {maximum}")]
    ResourceLimit {
        name: &'static str,
        value: i64,
        maximum: i64,
    },
    #[error("SSP_MAX_JOBS_PER_USER exceeds SSP_MAX_BUILDER_JOBS")]
    InconsistentLimits,
}

impl AppConfig {
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let get = |name: &str| {
            lookup(name)
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        let http_addr_text = get("SSP_HTTP_ADDR").unwrap_or_else(|| DEFAULT_HTTP_ADDR.to_string());
        let http_addr: SocketAddr = http_addr_text
            .parse()
            .map_err(|_| ConfigError::BadAddress(http_addr_text.clone()))?;
        let home = PathBuf::from(get("SSP_HOME").unwrap_or_else(|| DEFAULT_HOME.to_string()));
        let mut missing: Vec<&'static str> = REQUIRED
            .into_iter()
            .filter(|name| get(name).is_none())
            .collect();
        let require_access = match get("SSP_REQUIRE_ACCESS").as_deref() {
            None | Some("true") => true,
            Some("false") => false,
            Some(other) => return Err(ConfigError::BadSwitch(other.to_string())),
        };
        let dev_email = get("SSP_DEV_ACCESS_EMAIL").map(|email| email.to_lowercase());
        let access = if require_access {
            missing.extend(
                ACCESS_REQUIRED
                    .into_iter()
                    .filter(|name| get(name).is_none()),
            );
            let team_domain = get("SSP_ACCESS_TEAM_DOMAIN").map(team_domain).transpose()?;
            AccessMode::Required(team_domain.zip(get("SSP_ACCESS_AUD")).map(
                |(team_domain, audience)| AccessSettings {
                    team_domain,
                    audience,
                },
            ))
        } else if http_addr.ip().is_loopback() {
            AccessMode::Development(dev_email.clone())
        } else {
            return Err(ConfigError::AccessOffOffLoopback(http_addr));
        };
        let mcp_access = match (&access, get("SSP_MCP_ACCESS_AUD")) {
            (AccessMode::Required(Some(app)), Some(audience)) => {
                if audience == app.audience {
                    return Err(ConfigError::SameAudience);
                }
                Some(AccessSettings {
                    team_domain: app.team_domain.clone(),
                    audience,
                })
            }
            _ => None,
        };
        let session_days = match get("SSP_SESSION_DAYS") {
            None => DEFAULT_SESSION_DAYS,
            Some(text) => text
                .parse()
                .ok()
                .filter(|days| *days >= 1)
                .ok_or(ConfigError::BadSessionDays(text))?,
        };
        let audit_days = match get("SSP_AUDIT_DAYS") {
            None => DEFAULT_AUDIT_DAYS,
            Some(text) => text
                .bytes()
                .all(|byte| byte.is_ascii_digit())
                .then(|| text.parse::<i64>().ok())
                .flatten()
                .filter(|days| *days > 0 && days.checked_mul(86_400).is_some())
                .ok_or(ConfigError::BadAuditDays(text))?,
        };
        let cache_budget_gib = get("SSP_CACHE_BUDGET_GIB")
            .map(|text| {
                text.parse::<i64>()
                    .ok()
                    .filter(|gib| *gib >= 0)
                    .ok_or(ConfigError::BadCacheBudget(text))
            })
            .transpose()?;
        let limit = |name: &'static str, key: &str, default: i64| {
            let value = match get(name) {
                None => default,
                Some(text) => text
                    .bytes()
                    .all(|byte| byte.is_ascii_digit())
                    .then(|| text.parse::<i32>().ok())
                    .flatten()
                    .filter(|limit| *limit > 0)
                    .map(i64::from)
                    .ok_or(ConfigError::BadLimit { name, value: text })?,
            };
            if let Some(maximum) = resources::maximum(key)
                && value > maximum
            {
                return Err(ConfigError::ResourceLimit {
                    name,
                    value,
                    maximum,
                });
            }
            Ok(value)
        };
        let limits = Limits {
            jobs_per_user: limit(
                "SSP_MAX_JOBS_PER_USER",
                "max_jobs_per_user",
                DEFAULT_LIMITS.jobs_per_user,
            )?,
            builder_jobs: limit(
                "SSP_MAX_BUILDER_JOBS",
                "max_builder_jobs",
                DEFAULT_LIMITS.builder_jobs,
            )?,
            analysis_jobs: limit(
                "SSP_MAX_ANALYSIS_JOBS",
                "max_analysis_jobs",
                DEFAULT_LIMITS.analysis_jobs,
            )?,
        };
        if limits.jobs_per_user > limits.builder_jobs {
            return Err(ConfigError::InconsistentLimits);
        }
        let replays_per_user = limit(
            "SSP_MAX_REPLAYS_PER_USER",
            "max_replays_per_user",
            DEFAULT_REPLAYS_PER_USER,
        )?;
        let trials_per_sweep = limit(
            "SSP_MAX_TRIALS_PER_SWEEP",
            "max_trials_per_sweep",
            DEFAULT_TRIALS_PER_SWEEP,
        )?;
        Ok(Self {
            http_addr,
            ui_dir: home.join("ui").join("dist"),
            database_url: get("SSP_DATABASE_URL"),
            feed_login: get("SSP_FEED_DATABASE_URL")
                .map(|url| parse_login(&url))
                .transpose()?,
            archive_dir: get("SSP_ARCHIVE_DIR").map(PathBuf::from),
            span_dir: get("SSP_SPAN_DIR").map(PathBuf::from),
            rates_dir: get("SSP_RATES_DIR").map(PathBuf::from),
            candles_dir: get("SSP_CANDLES_DIR").map(PathBuf::from),
            whatif_dir: get("SSP_WHATIF_DIR").map(PathBuf::from),
            app_data_dir: get("SSP_APP_DATA_DIR").map(PathBuf::from),
            lot_master_url: get("SSP_LOT_MASTER_URL"),
            cache_dir: get("SSP_CACHE_DIR").map(PathBuf::from),
            cache_budget_gib,
            dev_access_email_ignored: require_access && dev_email.is_some(),
            access,
            mcp_access,
            admin: AdminSeed {
                username: get("SSP_ADMIN_USERNAME"),
                password: get("SSP_ADMIN_PASSWORD").map(Secret),
            },
            session_days,
            audit_days,
            limits,
            replays_per_user,
            trials_per_sweep,
            live: LiveSetup::from_lookup(get),
            running_dir: get("SSP_RUNNING_DIR").map(PathBuf::from),
            missing,
        })
    }

    pub fn is_complete(&self) -> bool {
        self.missing.is_empty()
    }
}

fn team_domain(text: String) -> Result<String, ConfigError> {
    let trimmed = text.trim_end_matches('/').to_string();
    let host = trimmed.strip_prefix("https://").or_else(|| {
        trimmed
            .strip_prefix("http://")
            .filter(|host| loopback(host))
    });
    match host {
        Some(host) if !host.is_empty() && !host.contains('/') => Ok(trimmed),
        _ => Err(ConfigError::BadTeamDomain(text)),
    }
}

fn loopback(host: &str) -> bool {
    host.parse::<SocketAddr>()
        .is_ok_and(|addr| addr.ip().is_loopback())
}

#[cfg(test)]
#[path = "../../../tests/unit/app/config.rs"]
mod tests;
