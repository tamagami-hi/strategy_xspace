use super::*;

#[test]
fn audit_days_refuses_zero_negative_signed_fractional_and_non_numeric_values() {
    for value in ["0", "-1", "+1", "1.0", "1e3", "a year"] {
        let result = AppConfig::from_lookup(lookup(&[("SSP_AUDIT_DAYS", value)]));
        assert!(result.is_err(), "SSP_AUDIT_DAYS={value} was accepted");
        let message = result.unwrap_err().to_string();
        assert!(message.contains("SSP_AUDIT_DAYS"));
    }
}

#[test]
fn audit_days_refuses_values_whose_duration_cannot_be_represented() {
    for value in [
        "106751991167301",
        "9223372036854775807",
        "99999999999999999999999999999999999999999999",
    ] {
        let result = AppConfig::from_lookup(lookup(&[("SSP_AUDIT_DAYS", value)]));
        assert!(result.is_err(), "SSP_AUDIT_DAYS={value} was accepted");
        assert!(result.unwrap_err().to_string().contains("SSP_AUDIT_DAYS"));
    }
}

#[test]
fn audit_days_keeps_the_planned_default_without_changing_session_days() {
    for unset in [None, Some(""), Some("  ")] {
        let config = AppConfig::from_lookup(|name| {
            (name == "SSP_AUDIT_DAYS")
                .then(|| unset.map(str::to_string))
                .flatten()
        })
        .unwrap();
        assert_eq!(config.audit_days, 365);
        assert_eq!(config.session_days, 7);
    }
}

#[test]
fn audit_days_reads_trimmed_whole_values_and_the_largest_representable_duration() {
    for (text, days) in [
        ("1", 1),
        (" 2 ", 2),
        ("730", 730),
        ("106751991167300", 106751991167300),
    ] {
        let config = AppConfig::from_lookup(lookup(&[("SSP_AUDIT_DAYS", text)])).unwrap();
        assert_eq!(config.audit_days, days);
    }
}
