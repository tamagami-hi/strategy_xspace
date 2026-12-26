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

#[test]
fn what_is_told_once_for_every_answer_is_to_the_last_bit_what_each_answer_alone_is_told() {
    let (cut, to) = wide();
    let ahead = Ahead::new(&cut, to);
    let reads = ahead.reads(LOW).unwrap();
    let stood = reads.stood.unwrap();
    let (at_moved, at_stood) = reads.places;
    for bend in [None, Some(growth(0.3)), Some(growth(-0.8))] {
        for (time, drift) in [(0.0, 0.0), (0.4, 0.3), (1.0, -1.1)] {
            let alone = Alone { time, drift, bend };
            let read = |sigmas: &[f64; STEPS + 1], place| match bend {
                None => at_time(sigmas, time),
                Some(growth) => sigmas[0] + growth.gained(reads.height, reads.gone_by, place),
            };
            let (moved, stood) = (read(&reads.moved, at_moved), read(&stood, at_stood));
            let grown = (drift * reads.passed).exp();
            for answer in [-1.0, -0.35, 0.0, 0.15, 1.0, 3.95] {
                let blend = (moved + answer * (stood - moved)) * grown;
                let height = (moved + answer * reads.tilt * reads.gone) * grown;
                let slope = (moved - answer * SLOPE * reads.gone) * grown;
                for (shape, by_hand) in Shape::ALL.into_iter().zip([blend, height, slope]) {
                    let told = reads.told(shape, alone).unwrap().at(answer);
                    let ruled = reads.sigma(shape.timed(alone, answer)).unwrap();
                    let bits = [told, ruled, by_hand].map(f64::to_bits);
                    assert_eq!(bits, [bits[2]; 3], "{shape:?} {alone:?} {answer}");
                }
            }
        }
    }
}

#[test]
fn a_place_that_only_the_smile_that_stands_still_misses_is_told_in_the_other_two_shapes() {
    let (cut, to) = wide();
    let mut reads = Ahead::new(&cut, to).reads(LOW).unwrap();
    reads.stood = None;
    let told = Shape::ALL.map(|shape| reads.told(shape, Alone::NOTHING).is_some());
    assert_eq!(told, [false, true, true]);
}
