use crate::results::settings::{DayOfWeek, VixAt, VixFilter, VixOp};
use crate::spec::support::{codes, edited, found};
use serde_json::json;
use time::macros::date;

#[test]
fn the_filters_read_as_the_base_view_s_shape() {
    let validation = edited(|doc| {
        doc["filters"] = json!({
            "dte": [0, 40], "weekdays": ["mon", "fri"],
            "vix": { "op": "below", "value_x100": 1500, "at": "day_open", "origin": "BANKNIFTY" },
            "regimes": null, "excluded_dates": ["2026-08-15"]
        });
    });
    assert!(validation.valid(), "{:?}", validation.issues);
    let filters = validation.document.unwrap().filters;
    assert_eq!(filters.dte, Some(vec![0, 40]));
    assert_eq!(filters.weekdays, Some(vec![DayOfWeek::Mon, DayOfWeek::Fri]));
    assert_eq!(
        filters.vix,
        Some(VixFilter {
            op: VixOp::Below,
            value_x100: 1_500,
            at: VixAt::DayOpen,
            origin: Some("BANKNIFTY".to_string()),
        })
    );
    assert_eq!(filters.excluded_dates, Some(vec![date!(2026 - 08 - 15)]));
}

#[test]
fn a_dte_outside_0_to_40_is_e_dte() {
    let validation = edited(|doc| doc["filters"]["dte"] = json!([0, 41, -1, 2.5]));
    assert_eq!(
        codes(&validation),
        [
            ("E_DTE".to_string(), "/filters/dte/1".to_string()),
            ("E_DTE".to_string(), "/filters/dte/2".to_string()),
            ("E_DTE".to_string(), "/filters/dte/3".to_string()),
        ]
    );
}

#[test]
fn a_bad_weekday_date_or_vix_setting_is_e_filter() {
    let validation = edited(|doc| {
        doc["filters"]["weekdays"] = json!(["monday"]);
        doc["filters"]["excluded_dates"] = json!(["2026-02-30", 20260815]);
        doc["filters"]["vix"] =
            json!({ "op": "over", "value_x100": -1, "at": "close", "origin": "INDIAVIX" });
    });
    assert_eq!(
        codes(&validation),
        [
            ("E_FILTER".to_string(), "/filters/weekdays/0".to_string()),
            ("E_FILTER".to_string(), "/filters/vix/op".to_string()),
            ("E_FILTER".to_string(), "/filters/vix/at".to_string()),
            (
                "E_FILTER".to_string(),
                "/filters/vix/value_x100".to_string()
            ),
            ("E_FILTER".to_string(), "/filters/vix/origin".to_string()),
            (
                "E_FILTER".to_string(),
                "/filters/excluded_dates/0".to_string()
            ),
            (
                "E_FILTER".to_string(),
                "/filters/excluded_dates/1".to_string()
            ),
        ]
    );
    let lower = edited(|doc| {
        doc["filters"]["vix"] =
            json!({ "op": "above", "value_x100": 0, "at": "entry", "origin": "nifty" });
    });
    assert!(found(&lower, "E_FILTER", "/filters/vix/origin"));
}

#[test]
fn regimes_read_their_labels_and_a_missing_filter_is_required() {
    let validation = edited(|doc| doc["filters"]["regimes"] = json!({ "vix_bucket": ["low"] }));
    assert!(!found(&validation, "E_FILTER", "/filters/regimes"));
    let unknown = edited(|doc| doc["filters"]["regimes"] = json!({ "gap": ["up"] }));
    assert!(found(&unknown, "E_FILTER", "/filters/regimes/gap"));
    let label = edited(|doc| doc["filters"]["regimes"] = json!({ "trend": ["sideways"] }));
    assert!(found(&label, "E_FILTER", "/filters/regimes/trend/0"));
    let shape = edited(|doc| doc["filters"]["regimes"] = json!(["low"]));
    assert!(found(&shape, "E_FILTER", "/filters/regimes"));
    let missing = edited(|doc| {
        doc["filters"].as_object_mut().unwrap().remove("weekdays");
    });
    assert!(found(&missing, "E_TYPE", "/filters/weekdays"));
}
