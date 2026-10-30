use axum::http::HeaderMap;
use axum::http::header::COOKIE;

pub const SESSION_COOKIE: &str = "ssp_session";
pub const CSRF_HEADER: &str = "x-ssp-csrf";

pub fn session_value(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|value| value.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find(|(name, value)| *name == SESSION_COOKIE && !value.is_empty())
        .map(|(_, value)| value.to_string())
}

pub fn set_session(value: &str, max_age_seconds: i64) -> String {
    format!(
        "{SESSION_COOKIE}={value}; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age={}",
        max_age_seconds.max(0)
    )
}

pub fn clear_session() -> String {
    set_session("", 0)
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/auth/cookie.rs"]
mod tests;
