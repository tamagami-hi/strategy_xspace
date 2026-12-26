use super::*;
use crate::whatif::peak::{Again, Reached, Went};

const PEAK: Peak = Peak {
    way: Way::Fall,
    both_sides: false,
    since: 1_678_868_940,
    highest: Reached {
        paise: 9_320,
        second: 1_678_871_160,
    },
    index_then_paise: Some(1_995_600),
    days_highest: Reached {
        paise: 11_050,
        second: 1_678_853_700,
    },
    again: Ok(Again {
        level_paise: 1_995_310,
        still_paise: -5_145,
    }),
    went: Ok(Went {
        index_paise: -2_430,
        time_paise: -200,
        cooled_paise: -230,
    }),
};
const PASSED: Sides = [Some(Outcome::Passed), None];

fn withheld(told: &Value, reason: &str) {
    for name in ["level_to_see_it_again_paise", "moves_still_paise", "went"] {
        assert_eq!(told[name], Value::Null, "{name}");
    }
    let missing = json!({
        "level_to_see_it_again": reason, "moves_still": reason, "went": reason,
    });
    assert_eq!(told["missing"], missing);
    assert_eq!(told["highest"]["paise"], json!(9_320));
}

#[test]
fn a_side_that_has_passed_tells_every_figure_in_paise_and_milliseconds() {
    let told = json!({
        "since_ts": 1_678_868_940_000_u64,
        "way": "fall",
        "highest": {"paise": 9_320, "ts": 1_678_871_160_000_u64, "spot_paise": 1_995_600},
        "days_highest": {"paise": 11_050, "ts": 1_678_853_700_000_u64},
        "level_to_see_it_again_paise": 1_995_310,
        "moves_still_paise": -5_145,
        "measured_as_far_percent": 3.0,
        "went": {"index_paise": -2_430, "time_paise": -200, "cooled_paise": -230},
        "missing": {},
    });
    assert_eq!(PEAK.answer(PASSED), told);
    assert_eq!(PEAK.untested(), told);
}

#[test]
fn until_its_own_side_has_passed_no_figure_of_the_rule_is_told() {
    let not_yet = "peak_not_judged_yet";
    withheld(&PEAK.answer([None, None]), not_yet);
    withheld(&PEAK.answer([None, Some(Outcome::Passed)]), not_yet);
    withheld(&PEAK.answer([Some(Outcome::TooFewDays), None]), not_yet);
    withheld(&PEAK.answer([Some(Outcome::Failed), None]), "peak_failed");
    let rose = Peak {
        way: Way::Rise,
        ..PEAK
    };
    withheld(&rose.answer(PASSED), not_yet);
}

#[test]
fn a_straddle_is_judged_by_no_side() {
    let straddle = Peak {
        both_sides: true,
        ..PEAK
    };
    let passed = [Some(Outcome::Passed); 2];
    withheld(&straddle.answer(passed), "peak_not_judged_yet");
}

#[test]
fn what_is_not_known_names_its_own_reason() {
    let further = Peak {
        index_then_paise: None,
        again: Err(Untold::OutOfReach),
        went: Err(Untold::PartOfTheSettlementIsKnown),
        ..PEAK
    };
    let told = further.answer(PASSED);
    let missing = json!({
        "highest.spot": "no_index",
        "level_to_see_it_again": "out_of_reach",
        "moves_still": "out_of_reach",
        "went": "part_of_the_settlement_is_known",
    });
    assert_eq!(told["missing"], missing);
    assert_eq!(told["highest"]["spot_paise"], Value::Null);
    assert_eq!(told["measured_as_far_percent"], json!(3.0));
}
