use super::*;
use crate::whatif::cut::cut;
use crate::whatif::cut::tests::{FORWARD, exact, moment, smile};
use crate::whatif::rules::{Ahead, Rule};

fn start() -> Cut {
    let index = FORWARD / (moment().rate * moment().years).exp();
    let start = crate::whatif::average::Moment { index, ..moment() };
    cut(&exact(FORWARD, start, smile), start).unwrap()
}

fn bent(cut: &Cut, left: f64, number: f64) -> Bent {
    Bending::of(cut, left).unwrap().by(number)
}

fn near(found: f64, expected: f64) {
    assert!((found - expected).abs() < 1e-12, "{found} for {expected}");
}

#[test]
fn with_the_number_0_the_smile_is_read_as_the_rule_reads_it_today() {
    let start = start();
    for left in [1.6, 0.9, 0.1] {
        let bent = bent(&start, left, 0.0);
        near(bent.height(), start.height);
        for x in [-0.012, -0.004, 0.0, 0.003, 0.011] {
            near(bent.at(&start, x).unwrap(), start.at(x).unwrap());
        }
    }
    let to = crate::whatif::average::Moment {
        tau: 0.9,
        ..start.moment
    };
    let ahead = Ahead::new(&start, to);
    let strike = ahead.strike_at(-0.006);
    let today = ahead.sigma(strike, Rule::Moves).unwrap();
    near(bent(&start, 0.9, 0.0).at(&start, -0.006).unwrap(), today);
}

#[test]
fn as_time_runs_the_bend_grows_the_tilt_by_its_root_and_the_money_gives_way() {
    let start = start();
    let grown: f64 = (1.6_f64 / 0.4).powf(0.5);
    let bent = bent(&start, 0.4, 0.5);
    let bend = start.curve.unwrap();
    near(bent.height(), start.height - (grown - 1.0) * bend);
    let x = 0.012;
    let (up, down) = (bent.at(&start, x).unwrap(), bent.at(&start, -x).unwrap());
    near(up - down, {
        let leans = 2.0 * start.tilt * x;
        let odd = start.at(x).unwrap() - start.at(-x).unwrap() - leans;
        leans * grown.sqrt() + odd * grown
    });
    let even = |x: f64| (start.at(x).unwrap() + start.at(-x).unwrap()) / 2.0 - start.height;
    near((up + down) / 2.0 - bent.height(), even(x) * grown);
}

#[test]
fn one_usual_move_away_the_mean_of_both_sides_stays_where_it_was() {
    let start = start();
    let mean = |at: &dyn Fn(f64) -> Option<f64>| {
        (at(start.height).unwrap() + at(-start.height).unwrap()) / 2.0
    };
    let before = mean(&|x| start.at(x));
    for number in [-1.0, 0.3, 2.0] {
        let bent = bent(&start, 0.8, number);
        near(mean(&|x| bent.at(&start, x)), before);
    }
    let nearer = bent(&start, 0.8, 0.3).height();
    let flatter = bent(&start, 0.8, -1.0).height();
    assert!(nearer < start.height && start.height < flatter);
}

#[test]
fn it_says_nothing_beyond_the_smile_or_without_a_bend_of_its_own() {
    let start = start();
    let last = start.points.last().unwrap().x;
    let bent = bent(&start, 0.8, 0.3);
    assert!(bent.at(&start, last).is_some() && bent.at(&start, last * 1.01).is_none());
    let unknown = Cut {
        curve: None,
        ..start
    };
    assert_eq!(Bending::of(&unknown, 0.8), None);
}
