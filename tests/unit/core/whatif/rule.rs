use super::*;
use crate::whatif::form::{After, Kind, Way};
use crate::whatif::growth::tests::growth;
use crate::whatif::limits::Limits;
use crate::whatif::make::tests::{BESIDE, beside, known_rules};

const FORM: Form = Form {
    shape: Shape::Height,
    kind: Kind::One,
};

pub(crate) fn inputs() -> Inputs {
    Inputs {
        files: 1,
        bytes: 2,
        sha256: "00".to_string(),
        admin_sha256: "ad".to_string(),
    }
}

pub(crate) fn chosen() -> ChosenRule {
    chosen_with(ChosenRule::dials_of(FORM, known_rules()))
}

pub(crate) fn chosen_with(years: Vec<YearDials>) -> ChosenRule {
    ChosenRule {
        version: FIRST_VERSION,
        made_on: "NIFTY".to_string(),
        form: FORM,
        commit: "26f8afb".to_string(),
        code_version: "1.11.0".to_string(),
        marks_sha256: Limits::PLAN.sha256(),
        marks_passed: true,
        inputs: inputs(),
        bends_sha256: None,
        years,
    }
}

const KEY: Key = Key {
    after: After::Sixty,
    group: Group::OneLeft,
    way: Way::Fall,
};

#[test]
fn a_written_rule_reads_back_the_same_with_the_dials_of_each_year() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("rule.json");
    let rule = chosen();
    let years: Vec<i32> = rule.years.iter().map(|held| held.year).collect();
    assert_eq!(years, [2020, 2021, 2022]);
    rule.write(&path).unwrap();
    let back = ChosenRule::read(&path).unwrap();
    assert_eq!(back, rule);
    for made in known_rules().iter().filter(|made| !made.is_empty()) {
        let in_year = back.for_year(made.year).unwrap();
        assert_eq!(in_year.shape(), Shape::Height);
        for key in Key::all() {
            let expected = made.at(FORM, key).map(|made| made.dial);
            assert_eq!(in_year.dial(key), expected);
            let marked = in_year.dials.iter().find(|held| held.key == key);
            let drift = made.at(FORM, key).map(|made| made.time.drift_inside);
            assert_eq!(marked.map(|held| held.drift_inside), drift);
            let inside = made.at(FORM, key).map(|made| made.all_inside());
            assert_eq!(marked.map(|held| held.inside), inside);
            let alone = made.at(FORM, key).map(|made| made.time.alone());
            assert_eq!(in_year.alone(key), alone);
        }
        assert!(in_year.dial(KEY).is_some());
    }
}

#[test]
fn a_rule_keeps_what_time_alone_does_beside_each_dial() {
    let years = ChosenRule::dials_of(FORM, &[beside(BESIDE)]);
    let rule = ChosenRule { years, ..chosen() };
    let key = Key {
        after: After::Close,
        ..KEY
    };
    let in_year = rule.for_year(2020).unwrap();
    assert_eq!(in_year.alone(key), Some(BESIDE.alone()));
    let alone = in_year.alone(key).unwrap();
    assert!((alone.time - 0.4).abs() < 1e-12 && (alone.drift - 0.3).abs() < 1e-12);
}

#[test]
fn a_year_no_rule_was_made_for_has_none() {
    let rule = chosen();
    assert!(rule.for_year(2019).is_none());
    assert!(rule.for_year(2023).is_none());
}

#[test]
fn a_rule_changed_by_hand_is_refused() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("rule.json");
    chosen().write(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    let bent = text.replacen("\"commit\": \"26f8afb\"", "\"commit\": \"26f8afc\"", 1);
    assert_ne!(bent, text);
    std::fs::write(&path, bent).unwrap();
    let refused = ChosenRule::read(&path);
    assert!(matches!(refused, Err(RuleError::Checksum)), "{refused:?}");
    for version in [0, 2] {
        let other = ChosenRule {
            version,
            ..chosen()
        };
        other.write(&path).unwrap();
        let refused = ChosenRule::read(&path).unwrap_err();
        assert!(matches!(refused, RuleError::Version(_)), "{refused:?}");
    }
    std::fs::write(&path, "{\"rule\":1}").unwrap();
    let refused = ChosenRule::read(&path);
    assert!(
        matches!(refused, Err(RuleError::Unreadable(_))),
        "{refused:?}"
    );
}

#[test]
fn a_rule_without_a_bend_is_written_as_before_and_one_with_it_reads_back() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("rule.json");
    let mut rule = chosen();
    rule.write(&path).unwrap();
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(!text.contains("bend"), "a rule of today knows no bend");
    rule.years[0].dials[0].bend = Some(growth(0.35));
    rule.bends_sha256 = Some("ab".to_string());
    rule.write(&path).unwrap();
    let back = ChosenRule::read(&path).unwrap();
    assert_eq!(back, rule);
    let key = rule.years[0].dials[0].key;
    let in_year = back.for_year(rule.years[0].year).unwrap();
    assert_eq!(in_year.alone(key).unwrap().bend, Some(growth(0.35)));
}

#[test]
fn a_day_takes_the_rule_of_its_year_and_a_later_year_changes_nothing() {
    let mut rule = chosen();
    let year = rule.years[0].year;
    let day = Date::from_ordinal_date(year, 200).unwrap();
    let told = |rule: &ChosenRule| rule.for_day(day).map(|held| held.dials.to_vec());
    let held = told(&rule).unwrap();
    assert_eq!(held, rule.years[0].dials);
    let mut later = rule.years[0].clone();
    later.year = 2099;
    rule.years.push(later);
    assert_eq!(told(&rule), Some(held));
    let before = Date::from_ordinal_date(1999, 1).unwrap();
    assert!(rule.for_day(before).is_none());
}

#[test]
fn a_year_s_usual_smile_is_read_back_by_the_days_it_was_made_from_if_each_holds_the_same() {
    let mut rule = chosen();
    let year = rule.years[0].year;
    assert_eq!(rule.growth(year, 0), None, "a rule of today");
    for held in &mut rule.years[0].dials {
        let left = held.from.days_left();
        held.bend = left.map(|left| growth(1.0 + left as f64));
    }
    assert_eq!(rule.growth(year, 0), Some(growth(1.0)));
    assert_eq!(rule.growth(year, 1), Some(growth(2.0)));
    let of_expiry_day = |held: &&mut KeyDial| held.key.group == Group::ExpiryDay;
    let lent = rule.years[0].dials.iter_mut().find(of_expiry_day).unwrap();
    (lent.from, lent.bend) = (Group::OneLeft, Some(growth(2.0)));
    assert_eq!(rule.growth(year, 0), Some(growth(1.0)), "days of its own");
    assert_eq!(rule.growth(year, 1), Some(growth(2.0)));
    assert_eq!(rule.growth(year, 2), None);
    assert_eq!(rule.growth(year + 1, 0), None);
    let of_one_left = |held: &&mut KeyDial| held.from == Group::OneLeft;
    let last = rule.years[0].dials.iter_mut().rfind(of_one_left);
    last.unwrap().bend = Some(growth(3.0));
    assert_eq!(rule.growth(year, 1), None);
    assert_eq!(rule.growth(year, 0), Some(growth(1.0)));
}
