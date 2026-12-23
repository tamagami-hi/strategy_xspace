use super::*;
use serde_json::json;

fn check(key: &str, value: Value) -> Result<Value, ApiError> {
    checked(key, value, Some(2), Some(1), false)
}

#[test]
fn known_editable_limits_are_exact_positive_integers() {
    for (key, value) in [
        ("max_jobs_per_user", 1),
        ("max_builder_jobs", 2),
        ("max_analysis_jobs", 2),
        ("max_replays_per_user", 1),
        ("max_trials_per_sweep", 5000),
        ("max_queued_jobs_per_user", 50),
    ] {
        assert_eq!(check(key, json!(value)).unwrap(), json!(value), "{key}");
    }
    assert_eq!(
        check("max_trials_per_sweep", json!(i32::MAX)).unwrap(),
        json!(i32::MAX)
    );
}

#[test]
fn quota_null_is_no_quota_zero_is_zero_and_large_bytes_are_not_rounded() {
    for value in [
        Value::Null,
        json!(0),
        json!(9_007_199_254_740_993_i64),
        json!(i64::MAX),
    ] {
        assert_eq!(
            check("default_user_quota_bytes", value.clone()).unwrap(),
            value
        );
    }
}

#[test]
fn limits_reject_null_strings_floats_booleans_nonpositive_and_overflow() {
    for value in [
        Value::Null,
        json!("1"),
        json!(1.0),
        json!(true),
        json!([]),
        json!({}),
        json!(0),
        json!(-1),
        json!(2_147_483_648_i64),
    ] {
        let result = check("max_trials_per_sweep", value.clone());
        assert!(result.is_err(), "accepted {value}");
        let error = result.unwrap_err();
        assert_eq!(error.code, "validation_failed");
        assert_eq!(error.details[0]["path"], "value");
    }
    assert!(check("default_user_quota_bytes", json!(-1)).is_err());
    assert!(check("default_user_quota_bytes", json!(u64::MAX)).is_err());
}

#[test]
fn concurrency_reaches_the_measured_resource_allocation() {
    for (key, value) in [
        ("max_builder_jobs", 4),
        ("max_analysis_jobs", 2),
        ("max_replays_per_user", 2),
    ] {
        assert_eq!(check(key, json!(value)).unwrap(), json!(value), "{key}");
    }
    assert_eq!(
        checked("max_jobs_per_user", json!(4), Some(4), Some(1), false).unwrap(),
        json!(4)
    );
}

#[test]
fn concurrency_never_exceeds_the_measured_resource_allocation() {
    for (key, value) in [
        ("max_builder_jobs", 5),
        ("max_analysis_jobs", 3),
        ("max_replays_per_user", 3),
        ("max_jobs_per_user", 5),
    ] {
        let result = check(key, json!(value));
        assert!(result.is_err(), "accepted {key}={value}");
        assert_eq!(result.unwrap_err().code, "validation_failed");
    }
}

#[test]
fn a_per_user_limit_cannot_exceed_the_current_global_builder_limit_in_either_update_order() {
    assert!(checked("max_jobs_per_user", json!(2), Some(1), Some(1), false).is_err());
    assert!(checked("max_builder_jobs", json!(1), Some(2), Some(2), false).is_err());
    assert_eq!(
        checked("max_jobs_per_user", json!(2), Some(2), Some(1), false).unwrap(),
        json!(2)
    );
    assert_eq!(
        checked("max_jobs_per_user", json!(1), Some(2), Some(2), false).unwrap(),
        json!(1)
    );
}

#[test]
fn arbitrary_keys_are_not_settings_and_cache_budget_uses_only_the_storage_route() {
    let unknown = check("unreviewed_cap", json!(1));
    assert!(unknown.is_err());
    assert_eq!(unknown.unwrap_err().code, "not_found");
    let cache = check("cache_budget_gib", json!(100));
    assert!(cache.is_err());
    let error = cache.unwrap_err();
    assert_eq!(error.code, "validation_failed");
    assert!(error.message.contains("/api/v1/admin/storage/budget"));
}

#[test]
fn the_test_stacks_profile_frees_its_counts_of_the_live_stacks_figures() {
    for (key, value) in [
        ("max_builder_jobs", 8),
        ("max_analysis_jobs", 3),
        ("max_replays_per_user", 3),
    ] {
        assert!(
            checked(key, json!(value), Some(2), Some(1), false).is_err(),
            "live accepted {key}={value}"
        );
        assert_eq!(
            checked(key, json!(value), Some(2), Some(1), true).unwrap(),
            json!(value),
            "{key}"
        );
    }
    assert_eq!(
        checked("max_jobs_per_user", json!(8), Some(8), Some(1), true).unwrap(),
        json!(8)
    );
    assert!(checked("max_jobs_per_user", json!(8), Some(2), Some(1), true).is_err());
    for key in ["job_room", "builder_job_memory_mib"] {
        let refused = checked(key, json!(1), Some(2), Some(1), true);
        assert_eq!(refused.unwrap_err().code, "not_found", "{key}");
    }
}

#[test]
fn sweep_threads_take_null_or_one_through_sixty_four() {
    for key in ["sweep_threads_candles", "sweep_threads_seconds"] {
        for value in [Value::Null, json!(1), json!(7), json!(64)] {
            assert_eq!(check(key, value.clone()).unwrap(), value, "{key} {value}");
        }
        for value in [
            json!(0),
            json!(65),
            json!(-1),
            json!("7"),
            json!(7.5),
            json!(true),
        ] {
            let error = check(key, value.clone()).unwrap_err();
            assert_eq!(error.code, "validation_failed", "{key} {value}");
        }
    }
}

#[test]
fn mcp_enabled_takes_true_or_false_only() {
    for value in [json!(true), json!(false)] {
        assert_eq!(check("mcp_enabled", value.clone()).unwrap(), value);
    }
    for value in [Value::Null, json!(1), json!("true"), json!(0)] {
        let error = check("mcp_enabled", value.clone()).unwrap_err();
        assert_eq!(error.code, "validation_failed", "{value}");
    }
}

#[test]
fn mcp_max_clients_takes_null_or_a_whole_number_from_one() {
    for value in [Value::Null, json!(1), json!(5), json!(i32::MAX)] {
        assert_eq!(
            check("mcp_max_clients", value.clone()).unwrap(),
            value,
            "{value}"
        );
    }
    for value in [
        json!(0),
        json!(-1),
        json!(2.5),
        json!("3"),
        json!(true),
        json!(i64::from(i32::MAX) + 1),
    ] {
        let error = check("mcp_max_clients", value.clone()).unwrap_err();
        assert_eq!(error.code, "validation_failed", "{value}");
    }
}
