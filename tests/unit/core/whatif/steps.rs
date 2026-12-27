use super::*;
use crate::archive::chain::columns::Side;
use crate::whatif::average::Settling;
use crate::whatif::behind::tests::{MadeDay, REMEMBERS, RULE, World};
use crate::whatif::form::{Dial, Key, Shape};
use crate::whatif::picture::at_the_money;
use crate::whatif::price::tests::{Play, play};

const SIDES: [Side; 2] = [Side::Call, Side::Put];

fn at(minute: usize, days_left: usize, test: impl Fn(&Steps<'_>, f64)) {
    let Play { world, today } = play(days_left);
    on(&world, &today, minute, test);
}

fn on(world: &World, today: &MadeDay, minute: usize, test: impl Fn(&Steps<'_>, f64)) {
    let known = world.known(today, minute);
    let behind = world.behind(today.day, REMEMBERS);
    let steps = Steps {
        known: &known,
        behind: &behind,
        dialled: &RULE,
    };
    test(&steps, at_the_money(&known).unwrap());
}

fn price(steps: &Steps<'_>, of: Contract) -> f64 {
    steps.known.prices().price(of.side, of.strike).unwrap()
}

#[test]
fn worth_now_and_time_value_are_the_price_and_time_takes_all_of_it_by_the_settlement() {
    at(200, 0, |steps, strike| {
        for side in SIDES {
            let of = Contract { side, strike };
            let premium = steps.premium(of).unwrap();
            let whole = premium.worth + premium.time;
            assert!((whole - price(steps, of)).abs() < 0.011, "{premium:?}");
            let (second, ends) = (steps.known.second(), steps.behind.settles());
            let by = |minutes: u64| steps.takes(of, second + minutes * MINUTE).unwrap();
            assert!(0.0 < by(15) && by(15) < by(60) && by(60) < by(120));
            let all = steps.takes(of, ends).unwrap();
            assert!((all - premium.time).abs() < 0.05, "{all} {premium:?}");
            assert_eq!(steps.takes(of, ends + MINUTE), None);
            assert_eq!(steps.takes(of, second), None);
        }
    });
}

#[test]
fn a_step_up_and_a_step_down_differ_as_gamma_says() {
    at(60, 1, |steps, strike| {
        let [call, put] = SIDES.map(|side| Contract { side, strike });
        let moved = |of, by| steps.moved(of, by).held.unwrap();
        let (up, down) = (moved(call, 50.0), moved(call, -50.0));
        assert!(up > 0.0 && down < 0.0 && up + down > 0.0);
        let (_, by_hand) = steps.by_the_formula(call).unwrap();
        let carried = steps.known.cut().forward / steps.known.cut().moment.index;
        let slope = (up - down) / 100.0;
        assert!((slope - by_hand.delta * carried).abs() < 0.03, "{slope}");
        assert!((moved(put, 50.0) - (up - 50.0 * carried)).abs() < 0.05);
        let smile = |by| steps.moved(call, by).with_the_smile.unwrap() - moved(call, by);
        assert!(smile(-50.0) > 0.0 && smile(50.0) > 0.0);
        let point = steps.by_a_point(call).unwrap();
        assert!(
            (point - by_hand.vega).abs() < 0.02 * by_hand.vega,
            "{point}"
        );
    });
}

#[test]
fn half_an_average_known_leaves_half_of_every_greek() {
    at(360, 0, |steps, strike| {
        let now = steps.known.cut().moment;
        let Settling::Part { left, mean } = now.settling else {
            panic!("no average has begun");
        };
        assert!((left - 0.5).abs() < 1e-12);
        let of = Contract {
            side: Side::Call,
            strike,
        };
        let (volatility, found) = steps.by_the_formula(of).unwrap();
        let rest = (strike - 0.5 * mean) / 0.5;
        let forward = steps.known.cut().forward;
        let whole = black76(Side::Call, forward, rest, now.years, now.rate, volatility).unwrap();
        for (found, whole) in [
            (found.price, whole.price),
            (found.delta, whole.delta),
            (found.gamma, whole.gamma),
        ] {
            assert!((found - whole / 2.0).abs() < 1e-12);
        }
        assert!((found.price - price(steps, of)).abs() < 0.011);
    });
}

#[test]
fn the_move_that_makes_good_what_time_takes_gives_the_price_back() {
    at(60, 1, |steps, strike| {
        for side in SIDES {
            let of = Contract { side, strike };
            for minutes in [15, 60] {
                let makes = steps.makes_good(&[of], minutes);
                let (way, by, other) = match side {
                    Side::Call => (Way::Rise, makes.up.unwrap(), makes.down),
                    Side::Put => (Way::Fall, makes.down.unwrap(), makes.up),
                };
                assert_eq!(other, None);
                assert!(by.abs() > 0.5 && by.abs() < 200.0, "{by}");
                let second = steps.known.second() + minutes * MINUTE;
                let cut = steps.known.cut();
                let index = cut.moment.index + by;
                let to = steps.behind.standing_at(cut, index, second);
                let rule = steps.rule(minutes as f64, way, to).unwrap();
                let then = predict(steps.known.cut(), rule, to, side, strike).unwrap();
                assert!((then - price(steps, of)).abs() < 0.011, "{then}");
            }
        }
    });
}

#[test]
fn both_of_a_straddle_are_made_good_together_by_a_move_either_way() {
    at(60, 1, |steps, strike| {
        let both = SIDES.map(|side| Contract { side, strike });
        let now: f64 = both.iter().map(|of| price(steps, *of)).sum();
        for minutes in [15, 60] {
            let makes = steps.makes_good(&both, minutes);
            let (up, down) = (makes.up.unwrap(), makes.down.unwrap());
            assert!(up > 0.5 && down < -0.5, "{up} {down}");
            let one = steps.makes_good(&both[..1], minutes).up.unwrap();
            assert!(up > one, "the put loses what the call gains: {up} {one}");
            let index = steps.known.cut().moment.index;
            let second = steps.known.second() + minutes * MINUTE;
            for by in [up, down] {
                let then = both
                    .iter()
                    .map(|of| steps.worth_at(*of, index + by, second));
                let then: f64 = then.map(Option::unwrap).sum();
                assert!((then - now).abs() < 0.011, "{then} {now}");
            }
        }
    });
}

#[test]
fn an_answer_that_grows_with_the_move_is_read_at_the_move_asked_for() {
    struct Grows;
    impl Dialled for Grows {
        fn shape(&self) -> Shape {
            RULE.shape()
        }
        fn alone(&self, key: Key) -> Option<Alone> {
            RULE.alone(key)
        }
        fn dial(&self, _: Key) -> Option<Dial> {
            Some(Dial::GrowsWithTheMove {
                level: 0.0,
                growth: 0.5,
            })
        }
    }
    at(60, 1, |steps, strike| {
        let steps = Steps {
            dialled: &Grows,
            ..*steps
        };
        let of = Contract {
            side: Side::Call,
            strike,
        };
        let now = steps.known.cut().moment;
        for by in [-20.0, -200.0] {
            let to = Moment {
                index: now.index + by,
                ..now
            };
            let answer = 0.5 * Ahead::new(steps.known.cut(), to).usual_days();
            let rule = steps.rule(AT_ONCE, Way::Fall, to).unwrap();
            let Rule::Slope(dials) = rule else {
                panic!("{rule:?}")
            };
            assert!((dials.answer - answer).abs() < 1e-12 && answer > 0.0);
            let then = predict(steps.known.cut(), rule, to, of.side, strike).unwrap();
            let gained = steps.moved(of, by).with_the_smile.unwrap();
            assert!((then - price(&steps, of) - gained).abs() < 0.011);
        }
    });
}

#[test]
fn a_strike_that_leaves_the_smile_goes_on_at_the_level_of_its_end() {
    at(60, 1, |steps, _| {
        let strikes = &steps.known.prices().strikes;
        let last = *strikes.last().unwrap();
        let of = Contract {
            side: Side::Call,
            strike: last,
        };
        let down = steps.moved(of, -600.0);
        assert!(down.held.unwrap() < 0.0 && down.with_the_smile.is_some());
        let put = Contract {
            side: Side::Put,
            strike: strikes[0],
        };
        let up = steps.moved(put, 600.0).held.unwrap();
        assert!(up < 0.0 && up > -price(steps, put) - 0.011, "{up}");
        let makes = steps.makes_good(&[of], 60);
        assert!(makes.up.is_some() && makes.down.is_none());
    });
}

#[test]
fn a_level_reached_later_is_worth_less_and_the_move_that_makes_good_is_worth_todays_price() {
    at(60, 1, |steps, strike| {
        let of = Contract {
            side: Side::Call,
            strike,
        };
        let (index, second) = (steps.known.cut().moment.index, steps.known.second());
        let by = |index: f64, minutes: u64| {
            let worth = steps.worth_at(of, index, second + minutes * MINUTE);
            worth.unwrap()
        };
        assert!((by(index, 0) - price(steps, of)).abs() < 0.011);
        let peak = index + 120.0;
        assert!(by(peak, 0) > by(peak, 60) && by(peak, 60) > by(peak, 180));
        let makes = steps.makes_good(&[of], 60).up.unwrap();
        assert!((by(index + makes, 60) - price(steps, of)).abs() < 0.011);
        let after = steps.behind.settles() + MINUTE;
        assert_eq!(steps.worth_at(of, index, after), None);
        assert_eq!(steps.worth_at(of, index, second - MINUTE), None);
    });
}

#[test]
fn on_an_expiry_day_a_level_that_is_held_is_the_settlement_s_own() {
    for minute in [300, 350] {
        at(minute, 0, |steps, strike| {
            let (cut, ends) = (steps.known.cut(), steps.behind.settles());
            let [call, put] = SIDES.map(|side| Contract { side, strike });
            for by in [-150.0, 150.0] {
                let index = cut.moment.index + by;
                let there = cut.forward * index / cut.moment.index;
                let settles = cut.moment.settling.forward(there);
                let found = [call, put].map(|of| steps.worth_at(of, index, ends).unwrap());
                let by_hand = [settles - strike, strike - settles].map(|worth| worth.max(0.0));
                for (found, by_hand) in found.iter().zip(by_hand) {
                    assert!((found - by_hand).abs() < 0.1, "{found} {by_hand}");
                }
                assert!(found[0] + found[1] > 20.0, "{found:?}");
            }
        });
    }
}

#[test]
fn on_an_expiry_day_a_move_makes_good_what_the_settlement_takes() {
    at(300, 0, |steps, strike| {
        let (now, ends) = (steps.known.second(), steps.behind.settles());
        for side in SIDES {
            let of = Contract { side, strike };
            for minutes in [60, (ends - now) / MINUTE] {
                let makes = steps.makes_good(&[of], minutes);
                let by = match side {
                    Side::Call => makes.up.unwrap(),
                    Side::Put => makes.down.unwrap(),
                };
                let index = steps.known.cut().moment.index + by;
                let then = steps.worth_at(of, index, now + minutes * MINUTE).unwrap();
                assert!((then - price(steps, of)).abs() < 0.011, "{then}");
                let most = price(steps, of) + (strike - steps.known.cut().forward).abs() + 1.0;
                assert!(by.abs() <= most, "{by} {most}");
            }
        }
    });
}
