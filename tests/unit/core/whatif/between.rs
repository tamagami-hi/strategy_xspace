use super::*;
use crate::whatif::form::{Dial, Shape};
use crate::whatif::growth::tests::growth;
use crate::whatif::rules::Dials;

pub(crate) struct ByMinutes;

const HOLDS_NO_LONG_FALL: Way = Way::Fall;

impl Dialled for ByMinutes {
    fn shape(&self) -> Shape {
        Shape::Slope
    }

    fn alone(&self, key: Key) -> Option<Alone> {
        let (time, drift) = match key.after {
            After::One => (0.0, 0.1),
            After::Five => (0.4, 0.3),
            After::Fifteen => (0.2, 0.3),
            After::Sixty => (0.8, -0.3),
            After::Long => (1.0, 0.0),
            After::Close => (9.0, 9.0),
        };
        Some(Alone {
            time,
            drift,
            bend: Some(growth(0.35)),
        })
    }

    fn dial(&self, key: Key) -> Option<Dial> {
        let level = match key.after {
            After::One => 1.0,
            After::Five => 2.0,
            After::Fifteen => 4.0,
            After::Sixty => 1.0,
            After::Long if key.way == HOLDS_NO_LONG_FALL => return None,
            After::Long => 0.0,
            After::Close => 9.0,
        };
        Some(Dial::GrowsWithTheMove { level, growth: 0.5 })
    }
}

fn read(minutes: f64, way: Way) -> Option<[f64; 3]> {
    let place = (Group::OneLeft, way);
    let rule = rule_after(minutes, &ByMinutes, place, (13.0, 2.0))?;
    let Rule::Slope(Dials { alone, answer }) = rule else {
        panic!("a rule of another shape: {rule:?}");
    };
    Some([alone.time, alone.drift, answer])
}

fn near(found: Option<[f64; 3]>, expected: [f64; 3]) {
    let found = found.expect("a rule");
    let is_near = |(found, expected): (&f64, &f64)| (found - expected).abs() < 1e-12;
    assert!(
        found.iter().zip(&expected).all(is_near),
        "{found:?} for {expected:?}"
    );
}

#[test]
fn a_measured_time_has_its_own_dials_and_one_between_lies_on_the_straight_line() {
    near(read(60.0, Way::Rise), [0.8, -0.3, 2.0]);
    near(read(15.0, Way::Rise), [0.2, 0.3, 5.0]);
    near(read(30.0, Way::Rise), [0.4, 0.1, 4.0]);
    near(read(120.0, Way::Rise), [0.96, -0.06, 1.2]);
    near(read(135.0, Way::Rise), [1.0, 0.0, 1.0]);
    near(read(1.0, Way::Rise), [0.0, 0.1, 2.0]);
    near(read(0.5, Way::Rise), [0.0, 0.1, 2.0]);
}

#[test]
fn between_two_measured_times_the_smile_bends_by_the_year_s_one_number() {
    let place = (Group::OneLeft, Way::Rise);
    let bend = |minutes| match rule_after(minutes, &ByMinutes, place, (13.0, 2.0)) {
        Some(Rule::Slope(dials)) => dials.alone.bend,
        _ => panic!("no rule"),
    };
    assert_eq!([30.0, 60.0, 120.0].map(bend), [Some(growth(0.35)); 3]);
}

#[test]
fn beyond_the_longest_time_and_beside_a_missing_dial_there_is_no_rule() {
    assert_eq!(read(136.0, Way::Rise), None);
    assert_eq!(read(120.0, Way::Fall), None);
    assert_eq!(read(135.0, Way::Fall), None);
    near(read(60.0, Way::Fall), [0.8, -0.3, 2.0]);
}
