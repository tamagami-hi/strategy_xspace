use super::*;
use crate::whatif::cut::cut;
use crate::whatif::cut::tests::{FORWARD, exact, moment, smile};
use crate::whatif::growth::tests::growth;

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

fn bent(answer: f64, number: f64) -> Dials {
    let alone = Alone {
        time: 0.0,
        drift: 0.2,
        bend: Some(growth(number)),
    };
    Dials { alone, answer }
}

#[test]
fn a_rule_that_bends_is_today_s_and_what_the_usual_smile_gains_in_every_shape_and_way_of_reading() {
    let (cut, to) = wide();
    let ahead = Ahead::new(&cut, to);
    let reads = ahead.reads(LOW).unwrap();
    let grown = (0.2 * ahead.passed()).exp();
    let place = ahead.to.place(LOW, ahead.forward).unwrap();
    let by_hand = |number: f64| {
        let gone_by = (gone(cut.moment.tau), gone(to.tau));
        let gained = growth(number).gained(cut.height, gone_by, place);
        (cut.at(place).unwrap() + gained) * grown
    };
    for number in [-0.5, 0.0, 0.3, 1.2] {
        for rule in [
            Rule::Slope(bent(0.0, number)),
            Rule::Height(bent(0.0, number)),
            Rule::Blend(bent(0.0, number)),
        ] {
            let found = ahead.sigma(LOW, rule).unwrap();
            assert!((found - by_hand(number)).abs() < 1e-12, "{rule:?}: {found}");
        }
        for rule in [
            Rule::Slope(bent(1.3, number)),
            Rule::Height(bent(0.7, number)),
            Rule::Blend(bent(0.4, number)),
        ] {
            let (one, other) = (ahead.sigma(LOW, rule), reads.sigma(rule));
            assert!((one.unwrap() - other.unwrap()).abs() < 1e-15, "{rule:?}");
        }
    }
    assert!(by_hand(1.2) != by_hand(0.0));
}

#[test]
fn without_a_gain_a_rule_is_the_one_whose_smile_keeps_its_shape() {
    let (cut, to) = wide();
    let ahead = Ahead::new(&cut, to);
    let dials = |bend: Option<Growth>| Dials {
        alone: Alone {
            bend,
            ..bent(0.6, 0.0).alone
        },
        answer: 0.6,
    };
    let still = Growth {
        gain: Default::default(),
        ..growth(1.0)
    };
    for strike in [24_750.0, LOW, 25_050.0, 25_200.0] {
        for shape in [Rule::Slope, Rule::Height, Rule::Blend] {
            let (one, other) = (shape(dials(Some(still))), shape(dials(None)));
            let found = ahead.sigma(strike, one).unwrap();
            assert!((found - ahead.sigma(strike, other).unwrap()).abs() < 1e-15);
        }
    }
}

#[test]
fn the_bend_just_read_does_not_enter_so_a_smile_read_wrong_is_wrong_by_no_more_than_today() {
    let (cut, to) = wide();
    let mut noisy = cut.clone();
    noisy.points.iter_mut().for_each(|point| {
        let heights = point.x / cut.height;
        point.sigma += 0.03 * cut.height * heights * heights;
    });
    noisy.curve = None;
    let sigma = |cut: &Cut, rule| Ahead::new(cut, to).sigma(LOW, rule).unwrap();
    let off = |rule| sigma(&noisy, rule) - sigma(&cut, rule);
    let (today, bends) = (
        off(Rule::Slope(bent(0.0, 0.0))),
        off(Rule::Slope(bent(0.0, 1.2))),
    );
    assert!(
        today > 0.0 && (today - bends).abs() < 1e-15,
        "{today} {bends}"
    );
}
