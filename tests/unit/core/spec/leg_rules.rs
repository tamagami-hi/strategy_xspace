use super::*;
use crate::spec::document::{LegLevel, ReentryKind};
use crate::spec::values::ParamOr;
use serde_json::{Value, json};

const OPTION: RuledLeg = RuledLeg { option: true };

fn risk(edit: impl FnOnce(&mut Value)) -> Value {
    let mut risk = json!({
        "stop_loss": { "type": "pct", "value": 25 },
        "target": null,
        "check_on": { "type": "ltp" }
    });
    edit(&mut risk);
    risk
}

fn read(body: &Value, leg: RuledLeg) -> Result<LegRules, Vec<Issue>> {
    read_leg_rules(&body.to_string(), leg)
}

fn codes(issues: &[Issue]) -> Vec<(String, String)> {
    issues
        .iter()
        .map(|issue| (issue.code.to_string(), issue.path.clone()))
        .collect()
}

#[test]
fn a_leg_s_rules_read_the_builder_s_risk_and_re_entry() {
    let body = json!({
        "risk": risk(|risk| risk["target"] = json!({ "type": "delta", "value": 0.6 })),
        "reentry": { "on": "stop_loss", "type": "re_cost", "max_count": 2 }
    });
    let rules = read(&body, OPTION).unwrap();
    assert!(matches!(rules.risk.target, Some(LegLevel::Delta { .. })));
    let reentry = rules.reentry.unwrap();
    assert_eq!(
        (reentry.kind, reentry.max_count),
        (ReentryKind::ReCost, ParamOr::Literal(2))
    );
    let bare = read(&json!({ "risk": risk(|_| {}) }), OPTION).unwrap();
    assert_eq!(bare.reentry, None);
}

#[test]
fn a_parameter_an_unknown_key_or_the_builder_s_own_refusals_come_back_as_issues() {
    let param =
        json!({ "risk": risk(|risk| risk["stop_loss"]["value"] = json!({ "param": "sl" })) });
    assert_eq!(
        codes(&read(&param, OPTION).unwrap_err()),
        [(
            "E_PARAM_UNKNOWN".to_string(),
            "/risk/stop_loss/value".to_string()
        )]
    );
    let unknown = json!({ "risk": risk(|_| {}), "momentum": null });
    assert_eq!(
        codes(&read(&unknown, OPTION).unwrap_err()),
        [("E_UNKNOWN_FIELD".to_string(), "/momentum".to_string())]
    );
    let flat =
        json!({ "risk": risk(|risk| risk["stop_loss"] = json!({ "type": "delta", "value": 0 })) });
    assert_eq!(
        codes(&read(&flat, OPTION).unwrap_err()),
        [("E_TYPE".to_string(), "/risk/stop_loss/value".to_string())]
    );
}

#[test]
fn the_simulator_judges_ltp_only_and_a_future_takes_no_delta() {
    for check_on in [
        json!({ "type": "touch" }),
        json!({ "type": "candle_close", "timeframe": "1m" }),
    ] {
        let body = json!({ "risk": risk(|risk| risk["check_on"] = check_on) });
        assert_eq!(
            codes(&read(&body, OPTION).unwrap_err()),
            [("E_TYPE".to_string(), "/risk/check_on".to_string())]
        );
    }
    let delta =
        json!({ "risk": risk(|risk| risk["target"] = json!({ "type": "delta", "value": 0.5 })) });
    assert_eq!(
        codes(&read(&delta, RuledLeg { option: false }).unwrap_err()),
        [("E_TYPE".to_string(), "/risk/target".to_string())]
    );
    assert!(read(&json!([]), OPTION).is_err());
    assert!(read_leg_rules("{", OPTION).is_err());
}
