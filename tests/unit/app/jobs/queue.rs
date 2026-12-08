use super::*;

#[test]
fn each_kind_reads_back_from_the_name_the_table_checks() {
    let names: Vec<&str> = Kind::ALL.iter().map(|kind| kind.name()).collect();
    assert_eq!(
        names,
        [
            "builder_run",
            "sweep",
            "walk_forward",
            "analysis",
            "market_read",
            "transcode",
            "registry_check",
            "lot_refresh",
            "rate_import"
        ]
    );
    for kind in Kind::ALL {
        assert_eq!(Kind::from_name(kind.name()), Some(kind));
    }
    assert_eq!(Kind::from_name("replay"), None);
}

#[test]
fn a_lease_lasts_a_minute_is_renewed_every_20_seconds_and_claims_wake_on_ssp_jobs() {
    assert_eq!(LEASE, Duration::seconds(60));
    assert_eq!(RENEW_EVERY, Duration::seconds(20));
    assert_eq!(CHANNEL, "ssp_jobs");
}
