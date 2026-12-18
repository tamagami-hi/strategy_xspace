use super::*;
use crate::spec::document::StrikeRule;
use crate::spec::read_params::defaults;
use crate::spec::support::edited;
use crate::spec::values::ParamOr;
use serde_json::json;
use time::macros::time;

#[test]
fn example_a_resolves_its_stop_at_the_parameter_s_value_or_a_trial_s() {
    let document = edited(|_| {}).document.unwrap();
    let resolved = resolve(&document, &defaults(&document.parameters)).unwrap();
    let stop = |document: &Document| document.legs[0].risk.stop_loss.clone();
    assert_eq!(
        stop(&resolved),
        Some(LegLevel::Pct {
            value: ParamOr::Literal(Percent(250_000_000))
        })
    );
    let trial = ParamValues::from([("sl_pct".to_string(), ParamValue::Number("30".to_string()))]);
    let resolved = resolve(&document, &trial).unwrap();
    assert_eq!(
        stop(&resolved),
        Some(LegLevel::Pct {
            value: ParamOr::Literal(Percent(300_000_000))
        })
    );
    assert_eq!(resolve(&document, &ParamValues::new()), None);
}

#[test]
fn every_kind_of_reference_resolves() {
    let validation = edited(|doc| {
        doc["parameters"] = json!({
            "sl_pct": { "value": 25, "sweep": null },
            "at": { "value": "09:25:00", "sweep": null }, "out": { "value": "15:10:00", "sweep": null },
            "lots": { "value": 2, "sweep": null }, "stop": { "value": -500000, "sweep": null },
            "strike": { "value": 2500000, "sweep": null }, "move": { "value": 1.5, "sweep": null },
            "count": { "value": 2, "sweep": null }, "slip": { "value": 0.25, "sweep": null },
            "points": { "value": 300, "sweep": null }
        });
        doc["timing"]["entry"] = json!({ "between": [{ "param": "at" }, "10:00:00"] });
        doc["timing"]["exit_time"] = json!({ "param": "out" });
        doc["timing"]["no_reentry_after"] = json!({ "param": "out" });
        doc["legs"][0]["lots"] = json!({ "param": "lots" });
        doc["legs"][0]["strike"] =
            json!({ "type": "exact_strike", "strike_paise": { "param": "strike" } });
        doc["legs"][0]["momentum"] = json!({ "type": "pct_up", "value": { "param": "move" } });
        doc["legs"][0]["reentry"]["max_count"] = json!({ "param": "count" });
        doc["legs"][1]["risk"]["target"] =
            json!({ "type": "points", "value_paise": { "param": "points" } });
        doc["legs"][1]["momentum"] = json!({ "type": "points_up", "value": { "param": "points" } });
        doc["overall_risk"]["stop_loss"]["value_paise"] = json!({ "param": "stop" });
        doc["slippage"]["pct_of_premium"] = json!({ "param": "slip" });
    });
    assert!(validation.valid(), "{:?}", validation.issues);
    let document = validation.document.unwrap();
    let resolved = resolve(&document, &defaults(&document.parameters)).unwrap();
    let clock = |t| ParamOr::Literal(Clock(t));
    assert_eq!(
        resolved.timing.entry,
        EntryTime::Between([clock(time!(09:25:00)), clock(time!(10:00:00))])
    );
    assert_eq!(resolved.timing.exit_time, Some(clock(time!(15:10:00))));
    assert_eq!(
        resolved.timing.no_reentry_after,
        Some(clock(time!(15:10:00)))
    );
    let leg = &resolved.legs[0];
    assert_eq!(leg.lots, ParamOr::Literal(2));
    assert_eq!(
        leg.strike.as_ref().map(|strike| &strike.rule),
        Some(&StrikeRule::ExactStrike {
            strike_paise: ParamOr::Literal(2_500_000)
        })
    );
    assert_eq!(
        leg.momentum,
        Some(Momentum::PctUp {
            value: ParamOr::Literal(Percent(15_000_000))
        })
    );
    assert_eq!(leg.reentry.as_ref().unwrap().max_count, ParamOr::Literal(2));
    let other = &resolved.legs[1];
    assert_eq!(
        other.risk.target,
        Some(LegLevel::Points {
            value_paise: ParamOr::Literal(300)
        })
    );
    assert_eq!(
        other.momentum,
        Some(Momentum::PointsUp {
            value: ParamOr::Literal(300)
        })
    );
    assert_eq!(
        resolved.overall_risk.unwrap().stop_loss,
        Some(OverallLevel::Mtm {
            value_paise: ParamOr::Literal(-500_000)
        })
    );
    assert_eq!(
        resolved.slippage.pct_of_premium,
        Some(ParamOr::Literal(Percent(2_500_000)))
    );
}
