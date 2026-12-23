use super::*;
use std::collections::HashMap;
use std::path::Path;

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
    assert_eq!(
        config.missing,
        [
            "SSP_ARCHIVE_DIR",
            "SSP_FEED_DATABASE_URL",
            "SSP_ACCESS_TEAM_DOMAIN",
            "SSP_FEED_ACCESS_AUD"
        ]
    );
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
        (
            "SSP_ACCESS_TEAM_DOMAIN",
            "https://team.cloudflareaccess.com",
        ),
        ("SSP_FEED_ACCESS_AUD", "feed-audience"),
    ]))
    .unwrap();
    assert!(config.is_complete());
    assert_eq!(config.bind.to_string(), "127.0.0.1:47451");
    assert_eq!(
        config.access,
        AccessMode::Required(Some(AccessSettings {
            team_domain: "https://team.cloudflareaccess.com".to_string(),
            audience: "feed-audience".to_string(),
        }))
    );
}

#[test]
fn access_off_needs_a_loopback_bind_and_never_a_public_one() {
    let config = FeedConfig::from_lookup(lookup(&[
        ("SSP_REQUIRE_ACCESS", "false"),
        ("SSP_FEED_BIND", "127.0.0.1:47451"),
        ("SSP_DEV_ACCESS_EMAIL", "dev@example.com"),
    ]))
    .unwrap();
    assert_eq!(
        config.access,
        AccessMode::Development(Some("dev@example.com".to_string()))
    );
    assert_eq!(config.missing, ["SSP_ARCHIVE_DIR", "SSP_FEED_DATABASE_URL"]);
    let refused = FeedConfig::from_lookup(lookup(&[("SSP_REQUIRE_ACCESS", "false")]));
    assert!(matches!(refused, Err(ConfigError::AccessOffOffLoopback(_))));
    let bad = FeedConfig::from_lookup(lookup(&[("SSP_REQUIRE_ACCESS", "maybe")]));
    assert!(matches!(bad, Err(ConfigError::BadSwitch(_))));
}

#[test]
fn the_folders_are_read_when_set_and_nothing_stands_in_for_them() {
    let config = FeedConfig::from_lookup(lookup(&[
        ("SSP_ARCHIVE_DIR", "/data/archive"),
        ("SSP_CACHE_DIR", "/data/store"),
    ]))
    .unwrap();
    assert_eq!(config.archive.as_deref(), Some(Path::new("/data/archive")));
    assert_eq!(config.cache.as_deref(), Some(Path::new("/data/store")));
    let bare = FeedConfig::from_lookup(lookup(&[])).unwrap();
    assert_eq!((bare.archive, bare.cache), (None, None));
}

#[test]
fn the_app_s_data_folder_is_not_read() {
    let without = FeedConfig::from_lookup(lookup(&[("SSP_ARCHIVE_DIR", "/data/archive")]));
    let with = FeedConfig::from_lookup(lookup(&[
        ("SSP_ARCHIVE_DIR", "/data/archive"),
        ("SSP_APP_DATA_DIR", "/app/data"),
    ]));
    assert_eq!(with.unwrap(), without.unwrap());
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

#[test]
fn the_candle_folder_is_read_and_unset_is_not_a_missing_setting() {
    let unset = FeedConfig::from_lookup(lookup(&[])).unwrap();
    assert_eq!(unset.candles, None);
    assert!(!unset.missing.contains(&"SSP_CANDLES_DIR"));
    let set = FeedConfig::from_lookup(lookup(&[("SSP_CANDLES_DIR", " /data/candles ")])).unwrap();
    assert_eq!(set.candles, Some(PathBuf::from("/data/candles")));
    assert_eq!(set.missing, unset.missing);
}
