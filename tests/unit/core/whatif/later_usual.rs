use super::*;
use crate::whatif::form::Group;
use crate::whatif::grown::tests::of;
use crate::whatif::growth::gone;
use crate::whatif::usual::SmilesOfDay;
use crate::whatif::usual::tests::smiles_of;
use time::Date;
use time::macros::date;

const EVERY: std::ops::Range<usize> = 0..PLACES.len();

fn day(date: Date, days_left: usize, (gain, level): (f64, f64)) -> Bending {
    let left = days_left as f64 + 0.5;
    let above = |place: usize| PLACES[place].abs() * (level + gain * gone(left));
    let smiles: SmilesOfDay = smiles_of(left, above);
    Bending {
        date,
        days_left,
        by_day: of(|place| PLACES[place].abs() * gain, EVERY),
        smiles,
        evening: None,
        morning: None,
    }
}

fn weeks() -> Vec<Bending> {
    let days = [
        (date!(2019 - 03 - 04), 3, (0.03, 0.10)),
        (date!(2019 - 03 - 05), 2, (0.01, 0.05)),
        (date!(2019 - 03 - 06), 1, (9.0, 9.0)),
        (date!(2019 - 03 - 08), 4, (0.02, 0.15)),
        (date!(2020 - 03 - 02), 3, (0.03, 0.10)),
        (date!(2020 - 03 - 03), 2, (0.05, 0.05)),
    ];
    days.map(|(date, left, truth)| day(date, left, truth))
        .into()
}

fn gain(told: &Option<Told>) -> f64 {
    let at_one = PLACES.iter().position(|place| *place == 1.0).unwrap();
    told.as_ref().unwrap().growth.gain[at_one]
}

fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-9, "{found} for {expected}");
}

#[test]
fn one_line_shares_its_gains_and_the_other_gives_each_group_its_own_from_the_days_before() {
    let found = lines(&weeks(), 2020..=2021, (1, 20));
    let [first, second] = &found[..] else {
        panic!("{found:?}")
    };
    assert_eq!((first.year, second.year), (2020, 2021));
    let [one, own] = &first.each;
    for (told, truth) in own.iter().zip([0.01, 0.03, 0.02]) {
        near(gain(told), truth);
    }
    for told in one {
        near(gain(told), 0.02);
        assert_eq!(told.as_ref().unwrap().days, 3);
    }
    let levels = [one, own].map(|line| line.clone().map(|told| told.unwrap().growth.level[7]));
    near(levels[1][0], 0.05);
    near(levels[0][0], 0.05 + (0.01 - 0.02) * gone(2.5));
    near(levels[1][2], 0.15);
    near(gain(&second.each[1][0]), 0.03);
}

#[test]
fn a_group_with_too_few_days_has_no_line_and_the_others_keep_theirs() {
    let found = lines(&weeks(), 2020..=2021, (2, 20));
    assert!(found[0].each.iter().flatten().all(Option::is_none));
    for line in &found[1].each {
        let held: Vec<bool> = line.iter().map(Option::is_some).collect();
        assert_eq!(held, [true, true, false], "4 or more has a day alone");
    }
    let [one, _] = &found[1].each;
    near(gain(&one[0]), (0.01 + 0.03 + 0.02 + 0.03 + 0.05) / 5.0);
}

#[test]
fn a_line_enters_a_rule_for_2_days_and_more_alone() {
    let found = lines(&weeks(), 2020..=2021, (1, 0));
    let bends = bends_of_a_line(&found, (Line::EachItsOwn, Later::Three));
    let held = bends.of(2020, Group::More).unwrap().growth();
    near(held.gain[7], 0.03);
    assert_eq!(bends.of(2020, Group::OneLeft), None);
    assert_eq!(bends.of(2022, Group::More), None);
    assert_eq!(bends.tried(Group::More).len(), 1, "both years are alike");
    assert!(bends.tried(Group::ExpiryDay).is_empty());
    let told = lines_json(&found);
    assert_eq!(told["each"].as_array().unwrap().len(), 2 * 2 * 3);
}
