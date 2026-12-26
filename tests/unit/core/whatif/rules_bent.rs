use super::*;
use crate::whatif::cut::cut;
use crate::whatif::cut::tests::{FORWARD, exact, moment, smile};

const LOW: f64 = 24_850.0;

fn wide() -> (Cut, Moment) {
    let index = FORWARD / (moment().rate * moment().years).exp();
    let start = Moment { index, ..moment() };
    let to = Moment {
        tau: 0.7,
        years: 0.5 / 365.0,
        index: index * 0.997,
        ..start
    };
    (cut(&exact(FORWARD, start, smile), start).unwrap(), to)
}

fn bent(answer: f64, bend: f64) -> Dials {
    let alone = Alone {
        time: 0.0,
        drift: 0.2,
        bend: Some(bend),
    };
    Dials { alone, answer }
}

#[test]
fn a_rule_that_bends_reads_the_smile_as_it_has_bent_in_every_shape_and_way_of_reading() {
    let (cut, to) = wide();
    let ahead = Ahead::new(&cut, to);
    let reads = ahead.reads(LOW).unwrap();
    let grown = (0.2 * ahead.passed()).exp();
    let place = ahead.to.place(LOW, ahead.forward).unwrap();
    let by_hand = |bend: f64| {
        let bending = Bending::of(&cut, to.tau).unwrap();
        bending.by(bend).at(&cut, place).unwrap() * grown
    };
    for bend in [-0.5, 0.0, 0.3, 1.2] {
        for rule in [
            Rule::Slope(bent(0.0, bend)),
            Rule::Height(bent(0.0, bend)),
            Rule::Blend(bent(0.0, bend)),
        ] {
            let found = ahead.sigma(LOW, rule).unwrap();
            assert!((found - by_hand(bend)).abs() < 1e-12, "{rule:?}: {found}");
        }
        for rule in [
            Rule::Slope(bent(1.3, bend)),
            Rule::Height(bent(0.7, bend)),
            Rule::Blend(bent(0.4, bend)),
        ] {
            let (one, other) = (ahead.sigma(LOW, rule), reads.sigma(rule));
            assert!((one.unwrap() - other.unwrap()).abs() < 1e-15, "{rule:?}");
        }
    }
    assert!(by_hand(1.2) != by_hand(0.0));
}

#[test]
fn with_the_number_0_a_rule_is_the_one_whose_smile_keeps_its_shape() {
    let (cut, to) = wide();
    let ahead = Ahead::new(&cut, to);
    let keeps = Dials {
        alone: Alone {
            bend: None,
            ..bent(0.6, 0.0).alone
        },
        answer: 0.6,
    };
    for strike in [24_750.0, LOW, 25_050.0, 25_200.0] {
        for shape in [Rule::Slope, Rule::Height, Rule::Blend] {
            let (one, other) = (shape(bent(0.6, 0.0)), shape(keeps));
            let found = ahead.sigma(strike, one).unwrap();
            assert!((found - ahead.sigma(strike, other).unwrap()).abs() < 1e-15);
        }
    }
}

#[test]
fn without_a_bend_a_rule_that_bends_says_nothing_and_the_others_go_on() {
    let (cut, to) = wide();
    let cut = Cut { curve: None, ..cut };
    let ahead = Ahead::new(&cut, to);
    let reads = ahead.reads(LOW).unwrap();
    let bends = Rule::Slope(bent(0.0, 0.3));
    assert_eq!((ahead.sigma(LOW, bends), reads.sigma(bends)), (None, None));
    let alone = Alone {
        bend: None,
        ..bent(0.0, 0.3).alone
    };
    let keeps = Rule::Slope(Dials { alone, answer: 0.0 });
    assert!(reads.sigma(keeps).is_some() && reads.sigma(Rule::Moves).is_some());
}
