use super::*;
use crate::mcp::call::MOST_BYTES;
use crate::mcp::support::{ID, TRIALS, cut, size, sweep_row};
use axum::http::StatusCode;

fn figure(value: Value) -> Value {
    json!({"trials_total": TRIALS, "trials_left_out": 0, "value": value, "unknown": null})
}

fn scope(window: Option<usize>) -> Value {
    let haircut = json!({"p_value": 0.123456789012345, "sharpe": 1.23456789012345, "haircut": 0.456789012345678});
    let tested = |trial: usize| {
        json!({
            "trial_index": trial, "t": 1.23456789012345, "p_value": 0.217890123456789,
            "holm": 0.987654321098765, "benjamini_hochberg": 0.876543210987654,
            "benjamini_yekutieli": 0.99999999999999,
        })
    };
    let adjusted: Vec<Value> = (0..TRIALS).map(tested).collect();
    json!({
        "window": window, "trials_total": TRIALS, "trials_left_out": 0, "family_trials": 4321,
        "family_left_out": 0, "flat_trials": 0, "sessions": 2019, "sessions_left_out": 0,
        "sessions_per_year": 248.123456789012, "carries_positions": false,
        "best": {"trial_index": 117, "objective_value": 1.98765432109876},
        "adjusted_p_values": figure(Value::Array(adjusted)),
        "deflated_sharpe": figure(json!({
            "probability": 0.765432109876543, "threshold": 0.95, "sharpe": 0.123456789012345,
            "benchmark": 0.098765432109876, "trials": TRIALS, "effective_trials": 12.3456789012345,
            "average_correlation": 0.87654321098765, "sharpe_variance": 0.00012345678901,
            "skew": -0.54321098765432, "kurtosis": 7.65432109876543,
        })),
        "backtest_length": figure(json!({
            "years": 3.45678901234567, "years_available": 7.89012345678901,
            "annual_sharpe": 1.23456789012345, "effective_trials": 12.3456789012345,
        })),
        "haircut": figure(json!({
            "t": 1.23456789012345, "p_value": 0.217890123456789, "bonferroni": haircut,
            "holm": haircut, "bhy": haircut,
        })),
        "t_hurdle": figure(json!({"t": 1.23456789012345, "hurdle": 3.12345678901234})),
        "pbo": {
            "trials_total": TRIALS, "trials_left_out": 0, "value": null, "unknown": "too_few_sessions",
        },
        "degradation": figure(json!({
            "slope": -0.12345678901234, "intercept": 0.01234567890123,
            "in_sample_mean": 0.12345678901234, "out_of_sample_mean": 0.01234567890123,
        })),
        "out_of_sample_loss": figure(json!(0.345678901234567)),
        "cpcv_paths": figure(json!({
            "paths": 7, "groups": 8, "median": 0.45678901234567, "spread": 0.34567890123456,
            "below_zero": 0.14285714285714,
        })),
        "plateau": figure(json!({
            "value": 1.98765432109876, "neighbours": 17, "possible": 26, "median": 1.23456789012345,
            "median_ratio": 0.62345678901234, "positive_share": 0.88235294117647, "worst": -0.3456789012345,
        })),
    })
}

fn sweep(scopes: Vec<Value>) -> Answer {
    let mut body = sweep_row();
    body["validation"] = json!({
        "sharpe_basis": "pnl_no_risk_free_deduction", "objective": "profit_factor", "scopes": scopes,
    });
    Answer {
        status: StatusCode::OK,
        body,
    }
}

#[test]
fn a_sweep_of_216_trials_fits_the_cap_with_the_best_trial_s_p_values_and_a_way_to_the_rest() {
    let whole = sweep(vec![scope(None)]);
    assert!(size(&whole.body) > MOST_BYTES);
    let route = whole.body.clone();
    let asked = json!({"sweep_id": ID});
    let shown = cut("get_sweep", whole, &asked);
    assert!(size(&shown) <= MOST_BYTES / 2, "{}", size(&shown));
    let (kept, given) = (
        &shown["validation"]["scopes"][0],
        &route["validation"]["scopes"][0],
    );
    for (figure, value) in given.as_object().unwrap() {
        if figure != "adjusted_p_values" {
            assert_eq!(&kept[figure], value, "{figure}");
        }
    }
    let tested = &kept["adjusted_p_values"]["value"];
    assert_eq!(tested["count"], TRIALS);
    assert_eq!(
        tested["best_trial"],
        given["adjusted_p_values"]["value"][117]
    );
    assert_eq!(shown["parameters"], route["parameters"]);
    let left_out = shown["left_out"].as_str().unwrap();
    assert!(
        left_out.contains("p_values")
            && left_out.contains("why a null figure is unknown: get_run_metrics"),
        "{left_out}"
    );
    let asked = json!({"sweep_id": ID, "p_values": true, "offset": 200});
    let rest = cut("get_sweep", sweep(vec![scope(None)]), &asked);
    assert!(size(&rest) <= MOST_BYTES, "{}", size(&rest));
    assert_eq!(rest["total"], TRIALS);
    let names = rest["adjusted_p_values"]["value"]["columns"]
        .as_array()
        .unwrap();
    let at = names.iter().position(|name| name == "trial_index").unwrap();
    assert_eq!(rest["adjusted_p_values"]["value"]["rows"][0][at], 200);
    assert!(rest["next_offset"].is_null());
}

#[test]
fn a_walk_forward_of_many_windows_fits_the_cap_and_gives_one_window_whole() {
    let scopes = || {
        (0..90)
            .map(|window| scope(Some(window)))
            .collect::<Vec<_>>()
    };
    let shown = cut("get_sweep", sweep(scopes()), &json!({"sweep_id": ID}));
    assert!(size(&shown) <= MOST_BYTES, "{}", size(&shown));
    let table = &shown["validation"]["scopes"];
    assert_eq!(table["rows"].as_array().unwrap().len(), 90);
    let names = table["columns"].as_array().unwrap();
    let cell = |name: &str| {
        let at = names.iter().position(|column| column == name);
        table["rows"][3][at.unwrap_or_else(|| panic!("{name}: {names:?}"))].clone()
    };
    assert_eq!(cell("window"), 3);
    assert_eq!(
        cell("deflated_sharpe_probability"),
        json!(0.765432109876543)
    );
    assert!(cell("pbo").is_null());
    assert_eq!(cell("unknown"), json!({"pbo": "too_few_sessions"}));
    let left_out = shown["left_out"].as_str().unwrap();
    assert!(
        left_out.contains("this tool with window")
            && left_out.contains("why a null figure is unknown: get_run_metrics"),
        "{left_out}"
    );
    let one = cut(
        "get_sweep",
        sweep(scopes()),
        &json!({"sweep_id": ID, "window": 3}),
    );
    let kept = one["validation"]["scopes"].as_array().unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0]["window"], 3);
    assert_eq!(kept[0]["plateau"], scope(Some(3))["plateau"]);
    let asked = json!({"sweep_id": ID, "window": 90});
    let refused = sweep_cut(sweep(scopes()), &asked).unwrap_err();
    assert!(
        refused.body().to_string().contains("0 to 89"),
        "{:?}",
        refused.body()
    );
    let asked = json!({"sweep_id": ID, "p_values": true});
    let refused = sweep_cut(sweep(scopes()), &asked).unwrap_err();
    assert!(
        refused.body().to_string().contains("window"),
        "{:?}",
        refused.body()
    );
}

#[test]
fn a_sweep_still_running_has_no_figures_and_says_so_when_they_are_asked_for() {
    let running = || {
        let mut body = sweep_row();
        body["validation"] = Value::Null;
        body["best_trial"] = Value::Null;
        Answer {
            status: StatusCode::OK,
            body,
        }
    };
    let shown = cut("get_sweep", running(), &json!({"sweep_id": ID}));
    assert_eq!(shown.get("validation"), Some(&Value::Null));
    assert_eq!(shown.get("best_trial"), Some(&Value::Null));
    for asked in [
        json!({"sweep_id": ID, "p_values": true}),
        json!({"sweep_id": ID, "window": 0}),
    ] {
        let refused = sweep_cut(running(), &asked).unwrap_err();
        assert!(
            refused.body().to_string().contains("when it ends"),
            "{refused:?}"
        );
    }
    let asked = json!({"sweep_id": ID, "window": 0});
    let refused = sweep_cut(sweep(vec![scope(None)]), &asked).unwrap_err();
    assert!(
        refused.body().to_string().contains("no windows"),
        "{refused:?}"
    );
}
