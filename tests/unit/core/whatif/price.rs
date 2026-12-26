use super::*;
use crate::whatif::along::Told;
use crate::whatif::along::tests::OneRule;
use crate::whatif::average::Moment;
use crate::whatif::behind::tests::{MadeDay, REMEMBERS, RULE, World, left, made_day, others};
use crate::whatif::form::{Dial, Key, Shape};
use crate::whatif::made::weekdays;
use crate::whatif::paths::{Dice, paths};
use crate::whatif::rules::{Ahead, Alone};
use crate::whatif::walk::tests::Bell;
use time::macros::date;

const DICE: Dice = Dice {
    seed: 8,
    paths: 53,
    least_past_days: 1,
};

pub(crate) struct Play {
    pub world: World,
    pub today: MadeDay,
}

pub(crate) fn play(days_left: usize) -> Play {
    let dates = weekdays(date!(2022 - 01 - 03), 150);
    let mut bell = Bell::new(21);
    let mut days = others(&dates[..130], &mut bell);
    let of = |at: usize| left(dates[at], dates[at + days_left], days_left);
    for at in (0..days.len()).step_by(4) {
        days[at] = made_day(of(at), &mut bell, (1.2, 0.0, 0.1));
    }
    let mut today = made_day(of(140), &mut bell, (0.3, 0.0, 0.0));
    today.ahead = [1.0, 1.003][days_left.min(1)];
    Play {
        world: World::of(&dates, days),
        today,
    }
}

const PUT: Side = Side::Put;
const CALL: Side = Side::Call;

fn near(found: f32, expected: f64, within: f64) {
    let off = (f64::from(found) - expected).abs();
    assert!(off <= within, "{found} for {expected}");
}

#[test]
fn at_the_start_every_contract_costs_what_the_chain_says() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let paths = paths(&known, &behind, &RULE, DICE).unwrap();
    let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
    let mut seen = 0;
    for side in [CALL, PUT] {
        for strike in known.prices().strikes.clone() {
            let real = known.prices().price(side, strike).unwrap();
            let priced = pricer.contract(Contract { side, strike });
            assert_eq!((priced.count, priced.values.len()), (53, 53 * 316));
            let start = priced.columns().at(0);
            assert!(start.iter().all(|price| *price == start[0]));
            near(start[0], real, 0.011);
            seen += usize::from(real > 5.0);
        }
    }
    assert!(seen > 20, "{seen}");
}

struct Timely(OneRule, f64);

impl Dialled for Timely {
    fn shape(&self) -> Shape {
        self.0.shape()
    }

    fn alone(&self, key: Key) -> Option<Alone> {
        let time = self.1;
        Some(Alone {
            time,
            ..self.0.alone(key)?
        })
    }

    fn dial(&self, key: Key) -> Option<Dial> {
        self.0.dial(key)
    }
}

#[test]
fn in_the_settlement_half_hour_the_smile_is_read_by_the_share_still_open() {
    let Play { world, today } = play(0);
    let (known, behind) = (world.known(&today, 355), world.behind(today.day, REMEMBERS));
    let paths = paths(&known, &behind, &RULE, DICE).unwrap();
    let shape = Shape::Slope;
    let rule = Timely(OneRule { shape, bent: false }, 0.5);
    let pricer = Pricer::new(&known, &behind, &paths, &rule).unwrap();
    let share = known.moment().settling.share();
    for (at, open) in [(0, 20.0), (5, 15.0), (15, 5.0)] {
        let shares = open / 30.0 / share;
        let times = (behind.left(355 + at) / behind.left(355)).sqrt();
        let found = pricer.minutes[at].stretch;
        assert!(
            (found - (shares * times).sqrt()).abs() < 1e-9,
            "{at}: {found}"
        );
    }
}

#[test]
fn within_the_first_run_a_price_is_the_measured_rule_s_near_and_far_out() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 130), world.behind(today.day, REMEMBERS));
    let (cut, timed) = (known.cut(), world.timed(today.day));
    let rate = cut.moment.rate;
    for (bent, time) in [(false, 0.0), (true, 0.0), (false, 1.0)] {
        let shape = Shape::Slope;
        let rule = Timely(OneRule { shape, bent }, time);
        let moves = [-0.011, -0.004, 0.0, 0.003, 0.012];
        let told = |minutes: usize, movement: f64| {
            let place = (behind.group(130), Way::of(0.0, movement));
            let times = (behind.left(130), behind.left(130 + minutes));
            Told::after(minutes as f64, &rule, place, known.evening().vix, times).unwrap()
        };
        let mut columns = [Vec::new(), Vec::new(), Vec::new()];
        for minutes in 0..=105 {
            for movement in moves.map(|by| by * f64::from(u8::from(minutes > 0))) {
                let (height, grown) = match minutes {
                    0 => (cut.height, 1.0),
                    _ => {
                        let told = told(minutes, movement);
                        (told.height(cut.height, cut.tilt, movement), told.grown())
                    }
                };
                let spot = cut.moment.index * movement.exp();
                let row = [spot, height, grown];
                columns
                    .iter_mut()
                    .zip(row)
                    .for_each(|(of, value)| of.push(value as f32));
            }
        }
        let paths = Paths::of(130, moves.len(), columns);
        let pricer = Pricer::new(&known, &behind, &paths, &rule).unwrap();
        for (side, strike) in [
            (PUT, 24_700.0),
            (PUT, 24_950.0),
            (CALL, 25_000.0),
            (CALL, 25_350.0),
            (PUT, 24_402.0),
        ] {
            let priced = pricer.contract(Contract { side, strike });
            for minutes in [1, 45, 105] {
                let second = known.second() + minutes as u64 * MINUTE;
                for (path, movement) in moves.into_iter().enumerate() {
                    let to = Moment {
                        tau: behind.left(130 + minutes),
                        years: timed.years(second),
                        rate,
                        index: cut.moment.index * movement.exp(),
                        settling: Settling::Whole,
                    };
                    let ahead = Ahead::new(cut, to);
                    let place = (behind.group(130), Way::of(0.0, movement));
                    let usual = (known.evening().vix, ahead.usual_days());
                    let rule = rule_after(minutes as f64, &rule, place, usual).unwrap();
                    let Some(sigma) = ahead.sigma(strike, rule) else {
                        continue;
                    };
                    let expected = ahead.price(side, strike, sigma).unwrap();
                    near(priced.columns().at(minutes)[path], expected, 0.02);
                }
            }
        }
    }
}

#[test]
fn a_contract_s_own_volatility_and_moment_on_a_path_give_its_price_back() {
    for (days_left, from, minutes) in [(1, 60, [0, 40, 250]), (0, 330, [0, 15, 38])] {
        let Play { world, today } = play(days_left);
        let known = world.known(&today, from);
        let behind = world.behind(today.day, REMEMBERS);
        let paths = paths(&known, &behind, &RULE, DICE).unwrap();
        let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
        let start = pricer.moment(3, 0).unwrap();
        assert!((start.index - known.moment().index).abs() < 0.002);
        assert_eq!(
            (start.tau, start.years),
            (known.moment().tau, known.moment().years)
        );
        for (side, strike) in [(PUT, 24_950.0), (CALL, 25_050.0)] {
            let contract = Contract { side, strike };
            let priced = pricer.contract(contract);
            for (path, minute) in [(3, minutes[0]), (17, minutes[1]), (52, minutes[2])] {
                let now = pricer.moment(path, minute).unwrap();
                let sigma = pricer.sigma(strike, path, minute).unwrap();
                let ahead =
                    Ahead::at_forward(known.cut(), now, now.index * pricer.carried(path, minute));
                let expected = ahead.price(side, strike, sigma).unwrap();
                near(priced.columns().at(minute)[path], expected, 0.001);
                let stands = [pricer.path_at(path, minute)];
                let found = pricer.each(contract, minute, &stands);
                near(found[0] as f32, expected, 0.001);
            }
        }
    }
}

#[test]
fn a_path_that_ended_has_neither_a_moment_nor_a_price() {
    for days_left in [0, 1] {
        let Play { world, today } = play(days_left);
        let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
        let mut spots = vec![known.moment().index as f32; 316];
        spots[100..].fill(f32::NAN);
        let paths = Paths::of(60, 1, [spots, vec![0.008; 316], vec![1.0; 316]]);
        let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
        let (last, after) = (pricer.moment(0, 99), pricer.moment(0, 100));
        assert!(last.is_some() && after.is_none());
        assert_eq!(pricer.sigma(25_000.0, 0, 100), None);
        let contract = Contract {
            side: CALL,
            strike: 24_000.0,
        };
        let of = |minute| pricer.each(contract, minute, &[pricer.path_at(0, minute)])[0];
        assert!(of(99) > 900.0 && of(100).is_nan() && of(315).is_nan());
    }
}

#[test]
fn a_call_less_a_put_is_the_forward_less_the_strike_on_every_path() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 200), world.behind(today.day, REMEMBERS));
    let paths = paths(&known, &behind, &RULE, DICE).unwrap();
    let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
    let carried = known.cut().forward / known.cut().moment.index;
    for strike in [22_000.0, 24_800.0, 25_000.0, 25_200.0] {
        let [call, put] = [CALL, PUT].map(|side| pricer.contract(Contract { side, strike }));
        assert_eq!(
            (call.unpriced, put.unpriced, call.beyond),
            (0, 0, strike < 24_000.0)
        );
        for minute in 0..paths.minutes() {
            let years = behind.years(known.second() + minute as u64 * MINUTE);
            let discount = (-known.cut().moment.rate * years).exp();
            let two = call
                .columns()
                .at(minute)
                .iter()
                .zip(put.columns().at(minute));
            for ((call, put), spot) in two.zip(paths.spot(minute)) {
                let expected = discount * (f64::from(*spot) * carried - strike);
                near(call - put, expected, 0.02);
            }
        }
    }
}

#[test]
fn an_expiry_day_settles_on_the_mean_of_each_path_s_own_last_half_hour() {
    let Play { world, today } = play(0);
    let behind = world.behind(today.day, REMEMBERS);
    for from in [240, 352] {
        let known = world.known(&today, from);
        let paths = paths(&known, &behind, &RULE, DICE).unwrap();
        let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
        let last = 375 - from;
        for path in [0, 17, 52] {
            let spot = |at: usize| match at < from {
                true => (today.logs[at].exp() * 100.0).round() / 100.0,
                false => f64::from(paths.spot(at - from)[path]),
            };
            let mean = (346..=375).map(spot).sum::<f64>() / 30.0;
            for strike in [24_950.0, 25_000.0, 25_050.0] {
                let [call, put] =
                    [CALL, PUT].map(|side| pricer.contract(Contract { side, strike }));
                near(
                    call.columns().at(last)[path],
                    (mean - strike).max(0.0),
                    0.02,
                );
                near(put.columns().at(last)[path], (strike - mean).max(0.0), 0.02);
                let half = 360 - from;
                let so_far = (346..=360).map(spot).sum::<f64>() / 15.0;
                let ahead = (so_far + spot(360)) / 2.0 - strike;
                let two = call.columns().at(half)[path] - put.columns().at(half)[path];
                near(two, ahead, 0.05);
            }
        }
    }
}

#[test]
fn along_a_path_the_chain_keeps_its_order() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 30), world.behind(today.day, REMEMBERS));
    let all = paths(&known, &behind, &RULE, DICE).unwrap();
    let lines = all.only(&[4, 40]);
    assert_eq!(lines.spots().path(1), all.spots().path(40));
    let pricer = Pricer::new(&known, &behind, &lines, &RULE).unwrap();
    let whole = Pricer::new(&known, &behind, &all, &RULE).unwrap();
    let strikes: Vec<f64> = (0..=24).map(|at| 24_400.0 + 50.0 * f64::from(at)).collect();
    let call = |strike: f64| pricer.contract(Contract { side: CALL, strike });
    let calls: Vec<Priced> = strikes.iter().map(|strike| call(*strike)).collect();
    let same = whole.contract(Contract {
        side: CALL,
        strike: strikes[9],
    });
    assert_eq!(calls[9].columns().path(1), same.columns().path(40));
    for minute in [0, 90, 210, 330] {
        for path in 0..2 {
            let at = |strike: usize| calls[strike].columns().at(minute)[path];
            for strike in 1..24 {
                assert!(at(strike - 1) + 0.005 >= at(strike));
                let butterfly = at(strike - 1) + at(strike + 1) - 2.0 * at(strike);
                assert!(butterfly > -0.02, "{minute} {path} {strike}: {butterfly}");
            }
        }
    }
}

#[test]
fn a_strike_beyond_the_last_is_marked_and_a_volatility_not_above_nothing_has_no_price() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let spot = known.moment().index as f32;
    let columns = [
        vec![spot; 316 * 2],
        [0.008, -0.02].repeat(316),
        vec![1.0; 316 * 2],
    ];
    let paths = Paths::of(60, 2, columns);
    let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
    let of = |strike| pricer.contract(Contract { side: PUT, strike });
    assert!(!of(24_400.0).beyond && !of(25_600.0).beyond);
    let (beyond, near) = (of(24_350.0), of(25_000.0));
    assert!(beyond.beyond && beyond.values[0] > 0.0);
    assert_eq!(near.unpriced, 316);
    let at = near.columns();
    assert!(at.path(1).iter().all(|price| price.is_nan()));
    assert!(at.path(0).iter().all(|price| *price > 0.0));
}

#[test]
fn a_small_tilt_grows_no_more_beyond_two_moves_and_a_small_bend_beyond_one() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let spot = known.moment().index as f32;
    let columns = [vec![spot; 316], vec![0.008; 316], vec![1.0; 316]];
    let paths = Paths::of(60, 1, columns);
    let pricer = Pricer::new(&known, &behind, &paths, &RULE).unwrap();
    let height = known.cut().points.last().unwrap().x / 4.0;
    let of = |place: f64, small: Small| pricer.slight(place * height, height, small) / height;
    let [tilt, bend] = [[0.0, 0.1, 0.0], [0.0, 0.0, 0.1]];
    for (place, tilted, bent) in [
        (0.5, 0.05, 0.025),
        (1.0, 0.1, 0.1),
        (2.0, 0.2, 0.1),
        (3.5, 0.2, 0.1),
    ] {
        assert!((of(place, tilt) - tilted).abs() < 1e-12);
        assert!((of(-place.min(2.0), tilt) + tilted).abs() < 1e-12);
        assert!((of(place, bend) - bent).abs() < 1e-12);
    }
}

#[test]
fn a_price_is_shown_to_five_paise_and_never_below_them() {
    let shown = [64.62, 64.63, 0.05, 0.01, 0.0].map(shown_paise);
    assert_eq!(shown, [6_460, 6_465, 5, 5, 5]);
}
