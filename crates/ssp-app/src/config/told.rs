use crate::config::{AccessMode, AppConfig};

pub fn access(config: &AppConfig) {
    if config.dev_access_email_ignored {
        tracing::warn!("SSP_DEV_ACCESS_EMAIL is ignored: Cloudflare Access is required");
    }
    match &config.access {
        AccessMode::Development(Some(email)) => {
            tracing::info!("development sign-in as {email}");
        }
        AccessMode::Development(None) => {
            tracing::warn!(
                "Access is off and SSP_DEV_ACCESS_EMAIL is unset: every request is refused"
            );
        }
        AccessMode::Required(_) => {}
    }
}
