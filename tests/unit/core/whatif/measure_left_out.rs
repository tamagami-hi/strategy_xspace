use super::tests::{TRUE, chosen_from, setting, true_market, whole};
use super::*;
use crate::whatif::days::FreeDay;
use crate::whatif::form::{After, Group, Key, Kind, Shape, Way};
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
    assert_eq!(measured.kept.errors.len(), 47);
}

#[test]
fn a_test_year_of_the_plan_without_a_rule_has_no_marks_and_is_named() {
    let whole = whole(TRUE);
    let mut lacking = setting(4);
    lacking.numbers.least_days = 7;
    let measured = whole.measured(&lacking);
    let ruled: Vec<i32> = measured.kept.years.iter().map(|rule| rule.year).collect();
    assert_eq!(ruled, [2021, 2022], "2019 has 6 days of each kind and side");
    assert_eq!(measured.untested_years, [2020]);
    assert!(measured.kept.choice.is_some() && measured.kept.marks.is_empty());
    let untested = measured.left_out.iter();
    let untested = untested.filter(|(_, reason)| reason == NO_RULE);
    assert_eq!(untested.count(), 48);
    lacking.tested_from = 2021;
    let measured = whole.measured(&lacking);
    assert_eq!(measured.untested_years, Vec::<i32>::new());
    assert_eq!(measured.kept.marks.len(), 3);
}

#[test]
fn a_year_before_the_first_test_year_teaches_and_is_judged_by_no_rule() {
    let mut later = setting(4);
    later.tested_from = 2021;
    let measured = whole(TRUE).measured(&later);
    let tested = measured.kept.errors.iter().map(|day| day.date.year());
    assert_eq!(tested.collect::<BTreeSet<i32>>(), BTreeSet::from([2021]));
    assert_eq!(measured.kept.choice.as_ref().unwrap().days, 24);
    let untested = measured.left_out.iter();
    let untested = untested.filter(|(_, reason)| reason == NO_RULE);
    assert_eq!(untested.count(), 48, "2019 and 2020");
    let learnt_from = |measured: &Measured| {
        let key = Key {
            after: After::Sixty,
            group: Group::OneLeft,
            way: Way::Fall,
        };
        let form = Form {
            shape: Shape::Height,
            kind: Kind::One,
        };
        let rule = measured.kept.years.iter().find(|rule| rule.year == 2021);
        rule.unwrap().at(form, key).unwrap().days
    };
    assert_eq!(learnt_from(&measured), learnt_from(true_market()));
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
    assert_eq!(
        (measured.looked.len(), measured.kept.errors.len()),
        (71, 47)
    );
    let rule = chosen_from(true_market());
    let examined = examine(&whole.days[24..48], (&rule, None), &setting(3), read);
    assert_eq!(
        (examined.errors.len(), examined.left_out),
        (23, expected.into())
    );
}
