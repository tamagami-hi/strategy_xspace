use crate::spec::document::{LegLevel, Momentum, Selection, StrikeRule};
use crate::spec::support::{edited, found};
use crate::spec::values::{ParamOr, Percent};
use serde_json::json;

#[test]
fn a_leg_takes_an_exact_strike_points_levels_a_target_and_momentum() {
    let validation = edited(|doc| {
        let leg = &mut doc["legs"][0];
        leg["strike"] = json!({ "type": "exact_strike", "strike_paise": 2_500_000 });
        leg["risk"]["stop_loss"] = json!({ "type": "points", "value_paise": 4000 });
        leg["risk"]["target"] = json!({ "type": "pct", "value": 12.5 });
        leg["risk"]["check_on"] = json!({ "type": "touch" });
        leg["momentum"] = json!({ "type": "points_down", "value": 500 });
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "10:30:00"] });
    });
    assert!(validation.valid(), "{:?}", validation.issues);
    let leg = &validation.document.unwrap().legs[0];
    assert_eq!(
        leg.strike,
        StrikeRule::ExactStrike {
            strike_paise: ParamOr::Literal(2_500_000)
        }
    );
    assert_eq!(
        leg.risk.stop_loss,
        Some(LegLevel::Points {
            value_paise: ParamOr::Literal(4_000)
        })
    );
    assert_eq!(
        leg.risk.target,
        Some(LegLevel::Pct {
            value: ParamOr::Literal(Percent(125_000_000))
        })
    );
    assert_eq!(
        leg.momentum,
        Some(Momentum::PointsDown {
            value: ParamOr::Literal(500)
        })
    );
}

#[test]
fn strike_rules_are_atm_or_up_to_twenty_listed_strikes_away() {
    for (text, selection) in [
        ("ATM", Selection::Atm),
        ("ITM1", Selection::Itm(1)),
        ("OTM20", Selection::Otm(20)),
    ] {
        assert_eq!(Selection::from_text(text), Some(selection));
        assert_eq!(selection.text(), text);
    }
    for refused in ["OTM21", "ITM0", "ITM01", "atm", "OTM", "ITM+1"] {
        assert_eq!(Selection::from_text(refused), None, "{refused}");
    }
    assert_eq!(Selection::all().len(), 41);
    let validation = edited(|doc| doc["legs"][1]["strike"]["selection"] = json!("OTM21"));
    assert!(found(&validation, "E_TYPE", "/legs/1/strike/selection"));
}

#[test]
fn features_of_a_leg_built_later_are_refused_naming_their_milestone() {
    let validation = edited(|doc| {
        let leg = &mut doc["legs"][0];
        leg["instrument"] = json!({ "type": "future", "slot": "current" });
        leg["risk"]["trailing"] = json!({ "x": {}, "y": {} });
        leg["risk"]["check_on"] = json!({ "type": "candle_close", "timeframe": "1m" });
        leg["on_target"] = json!({ "open_lazy": ["hedge"] });
        let other = &mut doc["legs"][1];
        other["strike"] = json!({ "type": "premium_range", "lower_paise": 1, "upper_paise": 2 });
        other["reentry"]["type"] = json!("re_asap");
        other["risk"]["stop_loss"] =
            json!({ "type": "expr_at_entry", "expr": "1", "as": "points" });
        doc["leg_settings"]["trail_to_breakeven"] = json!({ "mode": "all_legs" });
    });
    let messages: Vec<&str> = validation
        .issues
        .iter()
        .map(|i| i.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "on_target is built in B5; leave it empty",
            "future is built in B4",
            "trailing is built in B5; leave it empty",
            "candle_close is built in B4",
            "premium_range is built in B5",
            "expr_at_entry is built in B5",
            "re_asap is built in B5",
            "trail_to_breakeven is built in B5; leave it empty",
        ]
    );
}

#[test]
fn a_leg_with_no_strike_rule_or_a_null_risk_is_refused() {
    let validation = edited(|doc| {
        doc["legs"][0]["strike"] = json!(null);
        doc["legs"][1]["risk"] = json!(null);
        doc["legs"][1]["action"] = json!("short");
    });
    assert!(found(&validation, "E_TYPE", "/legs/0/strike"));
    assert!(found(&validation, "E_TYPE", "/legs/1/risk"));
    assert!(found(&validation, "E_TYPE", "/legs/1/action"));
}
