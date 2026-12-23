use super::*;
use std::collections::HashMap;

fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = pairs
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
    move |name| map.get(name).cloned()
}

const REQUIRED_SET: [(&str, &str); 5] = [
    (
        "SSP_DATABASE_URL",
        "postgres://ssp@ssp-postgres/strategy_space",
    ),
    ("SSP_ARCHIVE_DIR", "/data/archive"),
    ("SSP_APP_DATA_DIR", "/app/data"),
    (
        "SSP_ACCESS_TEAM_DOMAIN",
        "https://summer-wave-bff1.cloudflareaccess.com/",
    ),
    ("SSP_ACCESS_AUD", "aud-tag"),
];

fn with(extra: &[(&'static str, &'static str)]) -> Vec<(&'static str, &'static str)> {
    REQUIRED_SET.iter().chain(extra).copied().collect()
}

#[test]
fn nothing_set_lists_the_required_names_and_takes_the_image_defaults() {
    let config = AppConfig::from_lookup(lookup(&[])).unwrap();
    assert_eq!(
        config.missing,
        [
            "SSP_DATABASE_URL",
            "SSP_ARCHIVE_DIR",
            "SSP_APP_DATA_DIR",
            "SSP_ACCESS_TEAM_DOMAIN",
            "SSP_ACCESS_AUD"
        ]
    );
    assert!(!config.is_complete());
    assert_eq!(config.http_addr.to_string(), "0.0.0.0:47450");
    assert_eq!(config.ui_dir, PathBuf::from("/app/ui/dist"));
    assert_eq!(config.access, AccessMode::Required(None));
    assert_eq!(config.session_days, 7);
    assert_eq!(config.admin, AdminSeed::default());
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
        ("SSP_REQUIRE_ACCESS", "false"),
        ("SSP_HTTP_ADDR", "127.0.0.1:47450"),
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

#[test]
fn access_is_required_by_default_with_the_team_domain_trimmed() {
    let config = AppConfig::from_lookup(lookup(&REQUIRED_SET)).unwrap();
    assert_eq!(
        config.access,
        AccessMode::Required(Some(AccessSettings {
            team_domain: "https://summer-wave-bff1.cloudflareaccess.com".to_string(),
            audience: "aud-tag".to_string(),
        }))
    );
    let explicit =
        AppConfig::from_lookup(lookup(&with(&[("SSP_REQUIRE_ACCESS", "true")]))).unwrap();
    assert_eq!(explicit.access, config.access);
}

#[test]
fn a_team_domain_that_is_not_https_is_refused_unless_on_loopback() {
    for domain in [
        "http://team.cloudflareaccess.com",
        "team.cloudflareaccess.com",
        "https://",
        "https://team.cloudflareaccess.com/cdn-cgi",
    ] {
        let pairs = [("SSP_ACCESS_TEAM_DOMAIN", domain), ("SSP_ACCESS_AUD", "a")];
        let error = AppConfig::from_lookup(lookup(&pairs)).unwrap_err();
        assert_eq!(error, ConfigError::BadTeamDomain(domain.to_string()));
    }
    let local = [
        ("SSP_ACCESS_TEAM_DOMAIN", "http://127.0.0.1:4100"),
        ("SSP_ACCESS_AUD", "a"),
    ];
    let config = AppConfig::from_lookup(lookup(&local)).unwrap();
    let AccessMode::Required(Some(settings)) = config.access else {
        panic!("{:?}", config.access);
    };
    assert_eq!(settings.team_domain, "http://127.0.0.1:4100");
}

#[test]
fn access_off_on_loopback_takes_the_development_email_lower_cased() {
    let config = AppConfig::from_lookup(lookup(&[
        ("SSP_REQUIRE_ACCESS", "false"),
        ("SSP_HTTP_ADDR", "127.0.0.1:47450"),
        ("SSP_DEV_ACCESS_EMAIL", " Dev@Example.com "),
    ]))
    .unwrap();
    assert_eq!(
        config.access,
        AccessMode::Development(Some("dev@example.com".to_string()))
    );
    assert!(!config.dev_access_email_ignored);
    assert!(!config.missing.contains(&"SSP_ACCESS_TEAM_DOMAIN"));
    let without = AppConfig::from_lookup(lookup(&[
        ("SSP_REQUIRE_ACCESS", "false"),
        ("SSP_HTTP_ADDR", "[::1]:47450"),
    ]))
    .unwrap();
    assert_eq!(without.access, AccessMode::Development(None));
}

#[test]
fn access_off_on_another_address_is_refused() {
    let error = AppConfig::from_lookup(lookup(&[("SSP_REQUIRE_ACCESS", "false")])).unwrap_err();
    assert_eq!(
        error,
        ConfigError::AccessOffOffLoopback("0.0.0.0:47450".parse().unwrap())
    );
}

#[test]
fn the_development_email_is_ignored_while_access_is_required() {
    let config = AppConfig::from_lookup(lookup(&with(&[
        ("SSP_DEV_ACCESS_EMAIL", "dev@example.com"),
        ("SSP_HTTP_ADDR", "127.0.0.1:47450"),
    ])))
    .unwrap();
    assert!(config.dev_access_email_ignored);
    assert!(matches!(config.access, AccessMode::Required(Some(_))));
}

#[test]
fn a_switch_that_is_neither_true_nor_false_is_refused() {
    let error = AppConfig::from_lookup(lookup(&[("SSP_REQUIRE_ACCESS", "no")])).unwrap_err();
    assert_eq!(error, ConfigError::BadSwitch("no".to_string()));
}

#[test]
fn the_admin_seed_and_session_days_are_read_and_an_admin_email_is_not() {
    let config = AppConfig::from_lookup(lookup(&with(&[
        ("SSP_ADMIN_USERNAME", "operator"),
        ("SSP_ADMIN_PASSWORD", "a long enough password"),
        ("SSP_ADMIN_EMAIL", "beonedgellp@gmail.com"),
        ("SSP_SESSION_DAYS", "3"),
    ])))
    .unwrap();
    assert_eq!(
        config.admin,
        AdminSeed {
            username: Some("operator".to_string()),
            password: Some(Secret("a long enough password".to_string())),
        }
    );
    assert_eq!(config.session_days, 3);
    assert!(!format!("{config:?}").contains("a long enough password"));
}

#[test]
fn session_days_that_are_not_a_positive_number_are_refused() {
    for days in ["0", "-1", "seven"] {
        let error = AppConfig::from_lookup(lookup(&[("SSP_SESSION_DAYS", days)])).unwrap_err();
        assert_eq!(error, ConfigError::BadSessionDays(days.to_string()));
    }
}

#[test]
fn job_limits_default_to_one_two_and_two_and_read_the_environment() {
    let default = AppConfig::from_lookup(lookup(&REQUIRED_SET)).unwrap();
    assert_eq!(default.limits, DEFAULT_LIMITS);
    assert_eq!(
        (
            DEFAULT_LIMITS.jobs_per_user,
            DEFAULT_LIMITS.builder_jobs,
            DEFAULT_LIMITS.analysis_jobs
        ),
        (1, 2, 2)
    );
    let set = AppConfig::from_lookup(lookup(&with(&[
        ("SSP_MAX_JOBS_PER_USER", "2"),
        ("SSP_MAX_BUILDER_JOBS", "2"),
        ("SSP_MAX_ANALYSIS_JOBS", "1"),
    ])))
    .unwrap();
    assert_eq!(
        set.limits,
        Limits {
            jobs_per_user: 2,
            builder_jobs: 2,
            analysis_jobs: 1
        }
    );
}

#[test]
fn a_job_limit_that_is_not_a_positive_number_is_refused_naming_it() {
    let error = AppConfig::from_lookup(lookup(&[("SSP_MAX_BUILDER_JOBS", "0")])).unwrap_err();
    assert_eq!(
        error.to_string(),
        "SSP_MAX_BUILDER_JOBS is not a whole number from 1: 0"
    );
}

#[test]
fn the_feeds_login_is_read_from_its_url_and_a_malformed_one_is_refused() {
    let set = AppConfig::from_lookup(lookup(&with(&[(
        "SSP_FEED_DATABASE_URL",
        "postgres://ssp_feed:feed%20pw@ssp-postgres/strategy_space",
    )])))
    .unwrap();
    let login = set.feed_login.as_ref();
    let named = login.map(|login| (login.role.as_str(), login.password.0.as_str()));
    assert_eq!(named, Some(("ssp_feed", "feed pw")));
    let unset = AppConfig::from_lookup(lookup(&REQUIRED_SET)).unwrap();
    assert_eq!(unset.feed_login, None);
    let refused = AppConfig::from_lookup(lookup(&[(
        "SSP_FEED_DATABASE_URL",
        "postgres://ssp_feed@ssp-postgres/strategy_space",
    )]));
    assert_eq!(
        refused.err(),
        Some(ConfigError::FeedUrl(FeedUrlError::NoPassword))
    );
}

#[test]
fn the_archive_and_the_data_folder_are_read() {
    let config = AppConfig::from_lookup(lookup(&REQUIRED_SET)).unwrap();
    assert_eq!(config.archive_dir, Some(PathBuf::from("/data/archive")));
    assert_eq!(config.app_data_dir, Some(PathBuf::from("/app/data")));
    let unset = AppConfig::from_lookup(lookup(&[])).unwrap();
    assert_eq!((unset.archive_dir, unset.app_data_dir), (None, None));
}

#[test]
fn the_span_folder_is_read_and_unset_leaves_the_rest_complete() {
    let config = AppConfig::from_lookup(lookup(&REQUIRED_SET)).unwrap();
    assert_eq!(config.span_dir, None);
    assert!(config.is_complete());
    let set = with(&[("SSP_SPAN_DIR", "/data/span")]);
    let config = AppConfig::from_lookup(lookup(&set)).unwrap();
    assert_eq!(config.span_dir, Some(PathBuf::from("/data/span")));
}

#[test]
fn the_candle_folder_is_read_and_unset_leaves_the_rest_complete() {
    let config = AppConfig::from_lookup(lookup(&REQUIRED_SET)).unwrap();
    assert_eq!((&config.candles_dir, config.is_complete()), (&None, true));
    let set = with(&[("SSP_CANDLES_DIR", "/data/candles")]);
    let config = AppConfig::from_lookup(lookup(&set)).unwrap();
    assert_eq!(config.candles_dir, Some(PathBuf::from("/data/candles")));
}

#[test]
fn replay_and_trial_limits_use_only_the_planned_operational_defaults() {
    let config = AppConfig::from_lookup(lookup(&REQUIRED_SET)).unwrap();
    assert_eq!(
        (config.replays_per_user, config.trials_per_sweep),
        (1, 5000)
    );
    let config = AppConfig::from_lookup(lookup(&with(&[
        ("SSP_MAX_REPLAYS_PER_USER", "1"),
        ("SSP_MAX_TRIALS_PER_SWEEP", "123"),
    ])))
    .unwrap();
    assert_eq!((config.replays_per_user, config.trials_per_sweep), (1, 123));
}

#[test]
fn resource_limits_cannot_be_raised_without_a_new_measured_allocation() {
    for (name, value) in [
        ("SSP_MAX_BUILDER_JOBS", "5"),
        ("SSP_MAX_ANALYSIS_JOBS", "3"),
        ("SSP_MAX_REPLAYS_PER_USER", "3"),
        ("SSP_MAX_JOBS_PER_USER", "5"),
    ] {
        assert!(
            AppConfig::from_lookup(lookup(&[(name, value)])).is_err(),
            "{name}={value}"
        );
    }
    let values = [
        ("SSP_MAX_JOBS_PER_USER", "2"),
        ("SSP_MAX_BUILDER_JOBS", "1"),
    ];
    assert!(AppConfig::from_lookup(lookup(&values)).is_err());
}

#[test]
fn the_measured_allocation_admits_four_builder_jobs_two_analyses_and_two_replays_each() {
    let config = AppConfig::from_lookup(lookup(&with(&[
        ("SSP_MAX_JOBS_PER_USER", "4"),
        ("SSP_MAX_BUILDER_JOBS", "4"),
        ("SSP_MAX_ANALYSIS_JOBS", "2"),
        ("SSP_MAX_REPLAYS_PER_USER", "2"),
    ])))
    .unwrap();
    assert_eq!(
        (
            config.limits.jobs_per_user,
            config.limits.builder_jobs,
            config.limits.analysis_jobs,
            config.replays_per_user
        ),
        (4, 4, 2, 2)
    );
}

#[test]
fn operational_count_environment_values_are_exact_positive_int32_numbers() {
    for name in [
        "SSP_MAX_BUILDER_JOBS",
        "SSP_MAX_REPLAYS_PER_USER",
        "SSP_MAX_TRIALS_PER_SWEEP",
    ] {
        for value in ["+1", "0", "-1", "1.0", "1e3", "2147483648"] {
            assert!(
                AppConfig::from_lookup(lookup(&[(name, value)])).is_err(),
                "{name}={value}"
            );
        }
    }
}

#[path = "config/audit.rs"]
mod audit;

#[test]
fn a_cache_budget_is_a_whole_number_of_gib_and_has_no_default() {
    let read = |text: Option<&str>| {
        AppConfig::from_lookup(|name| match name {
            "SSP_CACHE_BUDGET_GIB" => text.map(str::to_string),
            _ => None,
        })
    };
    assert_eq!(read(None).unwrap().cache_budget_gib, None);
    assert_eq!(read(Some("1500")).unwrap().cache_budget_gib, Some(1500));
    for bad in ["-1", "1.5", "lots"] {
        assert!(matches!(
            read(Some(bad)),
            Err(ConfigError::BadCacheBudget(text)) if text == bad
        ));
    }
}

#[test]
fn the_mcp_audience_is_unset_set_or_refused_when_it_is_the_dashboards() {
    let unset = AppConfig::from_lookup(lookup(&REQUIRED_SET)).unwrap();
    assert_eq!(unset.mcp_access, None);
    assert!(unset.is_complete());
    let set = AppConfig::from_lookup(lookup(&with(&[("SSP_MCP_ACCESS_AUD", "mcp-tag")]))).unwrap();
    assert_eq!(
        set.mcp_access,
        Some(AccessSettings {
            team_domain: "https://summer-wave-bff1.cloudflareaccess.com".to_string(),
            audience: "mcp-tag".to_string(),
        })
    );
    let same = AppConfig::from_lookup(lookup(&with(&[("SSP_MCP_ACCESS_AUD", "aud-tag")])));
    assert_eq!(same.unwrap_err(), ConfigError::SameAudience);
    let off = AppConfig::from_lookup(lookup(&[
        ("SSP_REQUIRE_ACCESS", "false"),
        ("SSP_HTTP_ADDR", "127.0.0.1:47450"),
        ("SSP_MCP_ACCESS_AUD", "mcp-tag"),
    ]))
    .unwrap();
    assert_eq!(off.mcp_access, None);
}
