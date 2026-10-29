use super::*;
use std::collections::HashMap;

fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    move |name| map.get(name).cloned()
}

const REQUIRED_SET: [(&str, &str); 3] = [
    (
        "SSP_DATABASE_URL",
        "postgres://ssp@ssp-postgres/strategy_space",
    ),
    ("SSP_ARCHIVE_DIR", "/data/archive"),
    ("SSP_APP_DATA_DIR", "/app/data"),
];

#[test]
fn nothing_set_lists_the_three_required_names_and_takes_the_image_defaults() {
    let config = AppConfig::from_lookup(lookup(&[])).unwrap();
    assert_eq!(
        config.missing,
        ["SSP_DATABASE_URL", "SSP_ARCHIVE_DIR", "SSP_APP_DATA_DIR"]
    );
    assert!(!config.is_complete());
    assert_eq!(config.http_addr.to_string(), "0.0.0.0:47450");
    assert_eq!(config.ui_dir, PathBuf::from("/app/ui/dist"));
}

#[test]
fn every_required_variable_set_is_complete() {
    let config = AppConfig::from_lookup(lookup(&REQUIRED_SET)).unwrap();
    assert!(config.is_complete());
    assert!(config.missing.is_empty());
}

#[test]
fn the_database_url_is_read_when_set() {
    let config = AppConfig::from_lookup(lookup(&REQUIRED_SET)).unwrap();
    assert_eq!(
        config.database_url.as_deref(),
        Some("postgres://ssp@ssp-postgres/strategy_space")
    );
    let unset = AppConfig::from_lookup(lookup(&[])).unwrap();
    assert_eq!(unset.database_url, None);
}

#[test]
fn a_blank_value_counts_as_missing() {
    let config = AppConfig::from_lookup(lookup(&[
        (
            "SSP_DATABASE_URL",
            "postgres://ssp@ssp-postgres/strategy_space",
        ),
        ("SSP_ARCHIVE_DIR", "   "),
        ("SSP_APP_DATA_DIR", ""),
    ]))
    .unwrap();
    assert_eq!(config.missing, ["SSP_ARCHIVE_DIR", "SSP_APP_DATA_DIR"]);
}

#[test]
fn an_address_that_does_not_parse_is_refused_naming_the_value() {
    let error = AppConfig::from_lookup(lookup(&[("SSP_HTTP_ADDR", "nowhere")])).unwrap_err();
    assert_eq!(error, ConfigError::BadAddress("nowhere".to_string()));
    assert_eq!(
        error.to_string(),
        "SSP_HTTP_ADDR is not an address: nowhere"
    );
}

#[test]
fn a_set_address_is_the_listener() {
    let config = AppConfig::from_lookup(lookup(&[("SSP_HTTP_ADDR", " 127.0.0.1:47450 ")])).unwrap();
    assert_eq!(config.http_addr.to_string(), "127.0.0.1:47450");
}

#[test]
fn the_dashboard_is_served_from_the_home_ui_dist() {
    let config = AppConfig::from_lookup(lookup(&[("SSP_HOME", "/repo")])).unwrap();
    assert_eq!(config.ui_dir, PathBuf::from("/repo/ui/dist"));
}
