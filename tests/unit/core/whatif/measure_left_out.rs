use super::tests::{TRUE, chosen_from, setting, true_market, whole};
use super::*;
use crate::whatif::days::FreeDay;
use std::collections::BTreeMap;

#[test]
fn a_day_that_cannot_be_read_is_left_out_by_name_and_the_others_stay() {
    let whole = whole(TRUE);
    let spoilt = whole.days[30].day().date;
    let measured = measure(
        &whole.held.trading,
        &whole.days,
        &setting(4),
        |day: &FreeDay| match day.day().date == spoilt {
            true => Err("torn_tail".to_string()),
            false => whole.read(day),
        },
    );
    assert_eq!(measured.left_out[0], (spoilt, "torn_tail".to_string()));
    let others = measured.left_out[1..].iter().map(|(_, reason)| &**reason);
    assert_eq!(others.collect::<Vec<&str>>(), [NO_RULE; 24]);
    assert_eq!(measured.looked.len(), 71);
    assert_eq!(measured.errors.len(), 47);
}

#[test]
fn a_test_year_of_the_plan_without_a_rule_has_no_marks_and_is_named() {
    let whole = whole(TRUE);
    let mut lacking = setting(4);
    lacking.numbers.least_days = 7;
    let measured = whole.measured(&lacking);
    let ruled: Vec<i32> = measured.years.iter().map(|rule| rule.year).collect();
    assert_eq!(ruled, [2021, 2022], "2019 has 6 days of each kind and side");
    assert_eq!(measured.untested_years, [2020]);
    assert!(measured.choice.is_some() && measured.marks.is_empty());
    let untested = measured.left_out.iter();
    let untested = untested.filter(|(_, reason)| reason == NO_RULE);
    assert_eq!(untested.count(), 48);
    lacking.tested_from = 2021;
    let measured = whole.measured(&lacking);
    assert_eq!(measured.untested_years, Vec::<i32>::new());
    assert_eq!(measured.marks.len(), 3);
}

#[test]
fn a_day_on_which_no_option_has_a_price_is_not_judged_and_says_so() {
    let whole = whole(TRUE);
    let silent = whole.days[30].day().date;
    let read = |day: &FreeDay| match day.day().date == silent {
        true => {
            let minutes = whole.held.market.index(silent);
            Judged::of(*day.day(), minutes, BTreeMap::new(), &whole.held.known())
                .map_err(|reason| reason.name().to_string())
        }
        false => whole.read(day),
    };
    let expected = [(silent, NO_OPTION.to_string())];
    let measured = measure(&whole.held.trading, &whole.days, &setting(4), read);
    assert_eq!(measured.left_out[..1], expected);
    assert_eq!(measured.left_out.len(), 1 + 24);
    assert_eq!((measured.looked.len(), measured.errors.len()), (71, 47));
    let rule = chosen_from(true_market());
    let examined = examine(&whole.days[24..48], (&rule, None), &setting(3), read);
    assert_eq!(
        (examined.errors.len(), examined.left_out),
        (23, expected.into())
    );
}
