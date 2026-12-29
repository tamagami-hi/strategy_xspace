use super::tests::{ONE, at_nothing, dial, key, known, make_year, small};
use super::*;
use crate::whatif::form::{After, Way};

#[test]
fn a_form_with_two_dials_asks_its_own_group_s_one_dial_before_any_neighbour() {
    let mut days: Vec<DayCells> = (0..12)
        .map(|at| known(at, 10.0 + at as f64, Group::More, 1.0, 1.4))
        .collect();
    days.extend((12..19).map(|at| known(at, 12.0, Group::OneLeft, 1.0, 0.6)));
    let rule = make_year(&days, &at_nothing(2020), &small(), Ranges::None, 1);
    for kind in [Kind::CalmAndNervous, Kind::GrowsWithTheMove] {
        let form = Form { kind, ..ONE };
        let at = |group| rule.at(form, key(After::Close, group, Way::Fall)).unwrap();
        let own = at(Group::OneLeft);
        assert_eq!((own.from, own.days), (Group::OneLeft, 7), "{kind:?}");
        assert_eq!(own.dial, Dial::One { dial: 0.6 });
        assert_eq!(at(Group::ExpiryDay).dial, Dial::One { dial: 0.6 });
        let further = at(Group::More);
        assert_eq!((further.from, further.days), (Group::More, 12));
        assert!(!matches!(further.dial, Dial::One { .. }), "{kind:?}");
    }
}

#[test]
fn a_dial_that_grows_finds_its_level_and_its_growth() {
    let form = Form {
        kind: Kind::GrowsWithTheMove,
        ..ONE
    };
    let days: Vec<DayCells> = (0..12)
        .map(|at| {
            let usual_days = (at % 4) as f64;
            known(at, 12.0, Group::OneLeft, usual_days, 1.0 + 0.5 * usual_days)
        })
        .collect();
    let rule = make_year(&days, &at_nothing(2020), &small(), Ranges::Drawn, 1);
    let made = rule
        .at(form, key(After::Close, Group::OneLeft, Way::Fall))
        .unwrap();
    assert_eq!(
        made.dial,
        Dial::GrowsWithTheMove {
            level: 1.0,
            growth: 0.5
        }
    );
    assert_eq!(made.ranges, [[1.0, 1.0], [0.5, 0.5]]);
    assert!(!made.inside, "0.5 is the last growth tried");
}

#[test]
fn with_too_few_days_a_dial_is_its_neighbour_s_group_and_says_so() {
    let mut days: Vec<DayCells> = (0..8)
        .map(|at| known(at, 12.0, Group::More, 1.0, 1.4))
        .collect();
    days.extend((8..12).map(|at| known(at, 12.0, Group::OneLeft, 1.0, 0.6)));
    let rule = |least_days| {
        let numbers = Numbers {
            least_days,
            ..small()
        };
        make_year(&days, &at_nothing(2020), &numbers, Ranges::None, 1)
    };
    let one = |rule: &YearRule, group| {
        let made = rule.at(ONE, key(After::Close, group, Way::Fall))?;
        Some((dial(made), made.from, made.days))
    };
    let enough = rule(4);
    assert_eq!(one(&enough, Group::OneLeft), Some((0.6, Group::OneLeft, 4)));
    assert_eq!(
        one(&enough, Group::LastHour),
        Some((0.6, Group::OneLeft, 4))
    );
    let few = rule(5);
    assert_eq!(one(&few, Group::OneLeft), Some((1.4, Group::More, 8)));
    assert_eq!(one(&few, Group::ExpiryDay), Some((1.4, Group::More, 8)));
    assert_eq!(one(&rule(9), Group::OneLeft), None);
    let rises = few.at(ONE, key(After::Close, Group::More, Way::Rise));
    assert_eq!(rises, None);
}
