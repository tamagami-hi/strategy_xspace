use super::*;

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
