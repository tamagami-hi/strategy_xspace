use super::*;
use std::collections::HashMap;

fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    move |name| map.get(name).cloned()
}

#[test]
fn nothing_set_is_incomplete_and_binds_the_container_port() {
    let config = FeedConfig::from_lookup(lookup(&[])).unwrap();
    assert!(!config.is_complete());
    assert_eq!(config.bind.to_string(), "0.0.0.0:47451");
    assert_eq!(config.missing, ["SSP_ARCHIVE_DIR", "SSP_FEED_DATABASE_URL"]);
}

#[test]
fn every_required_variable_set_is_complete() {
    let config = FeedConfig::from_lookup(lookup(&[
        ("SSP_ARCHIVE_DIR", "/data/archive"),
        (
            "SSP_FEED_DATABASE_URL",
            "postgres://ssp_feed@ssp-postgres/strategy_space",
        ),
        ("SSP_FEED_BIND", "127.0.0.1:47451"),
    ]))
    .unwrap();
    assert!(config.is_complete());
    assert_eq!(config.bind.to_string(), "127.0.0.1:47451");
}

#[test]
fn a_blank_variable_counts_as_missing() {
    let config = FeedConfig::from_lookup(lookup(&[("SSP_ARCHIVE_DIR", "  ")])).unwrap();
    assert!(config.missing.contains(&"SSP_ARCHIVE_DIR"));
}

#[test]
fn a_bind_that_is_not_an_address_is_refused() {
    let error = FeedConfig::from_lookup(lookup(&[("SSP_FEED_BIND", "nowhere")])).unwrap_err();
    assert_eq!(
        error.to_string(),
        "SSP_FEED_BIND is not an address: nowhere"
    );
}
