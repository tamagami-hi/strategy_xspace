use super::tests::{both, summed};
use super::*;
use crate::greeks::black76;
use crate::whatif::added::{Adds, Wanted};
use crate::whatif::along::tests::OneRule;
use crate::whatif::behind::tests::RULE;
use crate::whatif::errors::Dialled;
use crate::whatif::fades::tests::wandering_behind;
use crate::whatif::fades::{BEND, GAP, SMALL, TILT};
use crate::whatif::follow::Follows;
use crate::whatif::form::Shape;
use crate::whatif::last_half::tests::month;
use crate::whatif::moves;
use crate::whatif::paths::{Dice, Paths, paths};
use crate::whatif::price::tests::{Play, play};
use crate::whatif::rules::Ahead;

const DICE: Dice = Dice {
    seed: 8,
    paths: 41,
    least_past_days: 1,
};
const A_PAISA: f64 = 0.01;

struct Held<'a> {
    known: &'a Known,
    behind: &'a Behind,
    paths: &'a Paths,
    pricer: &'a Pricer<'a>,
    dialled: &'a dyn Dialled,
}

fn on(days_left: usize, from: usize, dialled: &dyn Dialled, test: impl Fn(&Held<'_>, &Play)) {
    on_a(&play(days_left), from, dialled, test);
}

fn on_a(play: &Play, from: usize, dialled: &dyn Dialled, test: impl Fn(&Held<'_>, &Play)) {
    let known = play.world.known(&play.today, from);
    let behind = wandering_behind(&play.world, &play.today);
    let paths = paths(&known, &behind, dialled, DICE).unwrap();
    let pricer = Pricer::new(&known, &behind, &paths, dialled).unwrap();
    let held = Held {
        known: &known,
        behind: &behind,
        paths: &paths,
        pricer: &pricer,
        dialled,
    };
    test(&held, play);
}

fn near(found: f64, expected: f64, within: f64, said: &str) {
    let off = (found - expected).abs();
    assert!(off <= within, "{said}: {found} for {expected}");
}

impl Held<'_> {
    fn followed(&self, line: &Paths) -> Paths {
        let start = self.known.moment().index;
        let levels = line.spots().path(0).into_iter();
        let moved = levels.map(|level| (f64::from(level) / start).ln());
        let follows = Follows {
            known: self.known,
            behind: self.behind,
            dialled: self.dialled,
        };
        follows
            .along(&moved.collect::<Vec<f64>>(), Some(line))
            .unwrap()
    }

    fn on_a_line_of_its_own(&self, line: &Paths, of: Contract, minute: usize) -> f64 {
        let pricer = Pricer::new(self.known, self.behind, line, self.dialled).unwrap();
        pricer.each(of, minute, &[pricer.path_at(0, minute)])[0]
    }

    fn by_hand(
        &self,
        of: Contract,
        (path, stood, at): (usize, usize, usize),
        [tilt, bend]: [f64; 2],
    ) -> f64 {
        let (cut, behind, paths) = (self.known.cut(), self.behind, self.paths);
        let [spot, height, grown] = [paths.spot(stood), paths.height(stood), paths.grown(stood)]
            .map(|column| f64::from(column[path]));
        let gap = paths.small(path, stood)[GAP];
        let forward = spot * cut.forward / cut.moment.index * gap.exp();
        let tau = behind.left(paths.from + at);
        let years = behind.years(self.known.second() + at as u64 * MINUTE);
        let place = (of.strike / forward).ln() / tau.sqrt();
        let sigma = |x: f64| {
            let moves = x / height;
            let slight = tilt * moves.clamp(-2.0, 2.0) + bend * moves.powi(2).min(1.0);
            height + grown * (cut.at(x).unwrap() - cut.height) + height * slight
        };
        let above = cut.points.partition_point(|point| point.x < place);
        let [low, high] = [above - 1, above].map(|at| cut.points[at].x);
        let share = (place - low) / (high - low);
        let sigma = sigma(low) + share * (sigma(high) - sigma(low));
        let yearly = sigma * (tau / years).sqrt();
        let priced = black76(of.side, forward, of.strike, years, cut.moment.rate, yearly);
        priced.unwrap().price
    }

    fn agrees(&self, of: Contract, (path, minute): (usize, usize), own: f64) {
        let (pricer, at) = (self.pricer, (path, minute));
        let stands = [pricer.path_at(path, minute)];
        near(
            pricer.each(of, minute, &stands)[0],
            own,
            A_PAISA,
            "its stand",
        );
        let table = moves::on_a_line(pricer, of, at).unwrap();
        near(table[1][5].price.unwrap(), own, A_PAISA, "the table");
        let now = pricer.moment(path, minute).unwrap();
        if now.tau > 0.0 {
            let forward = now.index * pricer.carried(path, minute);
            let ahead = Ahead::at_forward(self.known.cut(), now, forward);
            let sigma = pricer.sigma(of.strike, path, minute).unwrap();
            let price = ahead.price(of.side, of.strike, sigma).unwrap();
            near(price, own, A_PAISA, "its own volatility and forward");
        }
        let line = self.paths.only(&[path]);
        let alone = self.on_a_line_of_its_own(&line, of, minute);
        near(alone, own, A_PAISA, "the path alone");
        let followed = self.followed(&line);
        let alone = self.on_a_line_of_its_own(&followed, of, minute);
        near(alone, own, 2.0 * A_PAISA, "the path followed");
    }
}

#[test]
fn a_contract_at_a_path_s_stand_costs_what_the_paths_say_and_its_forces_add_up_to_it() {
    let worlds = [(1, 60, [30, 100, 250, 315]), (0, 230, [5, 60, 110, 140])];
    for (days_left, from, minutes) in worlds {
        on(days_left, from, &RULE, |held, _| {
            let last = held.paths.minutes() - 1;
            let runs = held.paths.runs.iter().map(|drawn| drawn.run.from - from);
            assert!(runs.filter(|began| *began < last).count() >= 3);
            for contract in both(25_050.0) {
                let priced = held.pricer.contract(contract);
                for path in [2, 19, 40] {
                    for minute in minutes {
                        let own = f64::from(priced.columns().at(minute)[path]);
                        held.agrees(contract, (path, minute), own);
                    }
                    let told = along(held.pricer, &[contract], (path, last));
                    let start = told[0].unwrap().1;
                    for (minute, told) in told.iter().enumerate() {
                        let own = f64::from(priced.columns().at(minute)[path]);
                        let (told, price) = told.unwrap();
                        near(price, own, A_PAISA, "along the line");
                        near(summed(&told), own - start, A_PAISA, "the forces");
                    }
                    let gap = told[250.min(last)].unwrap().0.futures_gap;
                    assert!(gap.abs() > 0.1, "the futures gap stood still: {gap}");
                }
            }
            for of in [GAP, TILT, BEND] {
                let small = held.paths.small(19, 100)[of];
                assert!(small.abs() > 1e-5, "{of}: {small}");
            }
        });
    }
}

#[test]
fn in_the_last_half_hour_of_a_monthly_expiry_a_path_is_followed_with_its_own_lender() {
    let leans = OneRule {
        shape: Shape::Height,
        bent: true,
    };
    on_a(&month(2.0).into_play(), 300, &leans, |held, _| {
        let from: Vec<usize> = held.paths.runs.iter().map(|run| run.run.from).collect();
        assert_eq!(from, [300, 345]);
        let lender = held.paths.runs[1].taken[0] as usize;
        assert!(lender > held.behind.alike().len());
        for path in [0, 19, 40] {
            let line = held.paths.only(&[path]);
            let followed = held.followed(&line);
            for minute in 0..line.minutes() - 1 {
                let [own, height] = [&line, &followed].map(|line| line.height(minute)[0]);
                near(f64::from(height / own), 1.0, 1e-4, "its height");
            }
        }
        for contract in both(25_050.0) {
            let priced = held.pricer.contract(contract);
            for path in [0, 19, 40] {
                for minute in [20, 45, 60, 74] {
                    let own = f64::from(priced.columns().at(minute)[path]);
                    held.agrees(contract, (path, minute), own);
                }
            }
        }
    });
}

#[test]
fn time_takes_on_a_line_from_the_tilt_and_the_bend_that_the_line_holds_there() {
    let unbent = OneRule {
        shape: Shape::Slope,
        bent: false,
    };
    on(1, 60, &unbent, |held, _| {
        for (path, minute) in [(2, 100), (19, 200), (40, 255)] {
            for contract in both(25_150.0) {
                let second = held.known.second() + (minute as u64 + 60) * MINUTE;
                let at = (path, minute);
                let found = held.pricer.takes(held.behind, (contract, second), at);
                let stands = [held.pricer.path_at(path, minute)];
                let [now, then] = [minute, minute + 60]
                    .map(|minute| held.pricer.each(contract, minute, &stands)[0]);
                near(found.unwrap(), now - then, 0.02, "an hour");
            }
        }
    });
}

#[test]
fn an_hour_on_a_followed_line_takes_what_its_own_tilt_and_bend_say_by_hand() {
    let unbent = OneRule {
        shape: Shape::Slope,
        bent: false,
    };
    on(1, 60, &unbent, |held, _| {
        let mut told = 0;
        for path in 0..DICE.paths {
            let line = held.followed(&held.paths.only(&[path]));
            let pricer = Pricer::new(held.known, held.behind, &line, held.dialled).unwrap();
            let minute = 200;
            let [_, tilt, bend] = held.paths.small(path, minute);
            let second = held.known.second() + (minute as u64 + 60) * MINUTE;
            for contract in [24_900.0, 25_050.0, 25_200.0].map(both).concat() {
                let hour = |small: [f64; 2]| {
                    let at = |at| held.by_hand(contract, (path, minute, at), small);
                    at(minute) - at(minute + 60)
                };
                let own = hour([tilt, bend]);
                let found = pricer.takes(held.behind, (contract, second), (0, minute));
                near(found.unwrap(), own, 0.02, "an hour by hand");
                told += usize::from((own - hour([0.0; 2])).abs() > 0.1);
            }
        }
        assert!(told >= 5, "{told}");
    });
}

#[test]
fn of_ten_chosen_paths_each_keeps_its_own_day_its_forces_its_volatility_and_its_time() {
    on(1, 60, &RULE, |held, _| {
        let runs = &held.paths.runs;
        let is_another = |path: &usize| runs.iter().all(|run| run.taken[*path] != run.taken[0]);
        let others = (1..DICE.paths).filter(is_another).take(9);
        let ten: Vec<usize> = std::iter::once(0).chain(others).collect();
        assert_eq!(ten.len(), 10);
        let chosen = held.paths.only(&ten);
        let pricer = Pricer::new(held.known, held.behind, &chosen, held.dialled).unwrap();
        let (last, legs) = (chosen.minutes() - 1, both(25_050.0));
        for (place, path) in ten.into_iter().enumerate() {
            for (own, run) in chosen.runs.iter().zip(runs) {
                assert_eq!(own.taken[place], run.taken[path]);
            }
            let [own, whole] = [(&pricer, place), (held.pricer, path)].map(|(pricer, path)| {
                let each = [30, 100, 250].map(|minute| {
                    let second = held.known.second() + (minute as u64 + 60) * MINUTE;
                    let at = (path, minute);
                    let sigma = pricer.sigma(legs[0].strike, path, minute).unwrap();
                    let takes = pricer.takes(held.behind, (legs[0], second), at).unwrap();
                    (pricer.path_at(path, minute), sigma, takes)
                });
                (each, along(pricer, &legs, (path, last)))
            });
            assert_eq!(own, whole, "{place}");
        }
    });
}

#[test]
fn a_bent_line_keeps_its_path_s_small_moves_and_a_named_day_stands_as_at_the_start() {
    on(1, 60, &RULE, |held, play| {
        let adds = Adds {
            known: held.known,
            behind: held.behind,
            dialled: &RULE,
            paths: held.paths,
        };
        let level = f64::from(held.paths.spot(200)[19]);
        let second = held.known.second() + 200 * MINUTE;
        let bent = adds.line(Wanted::Target { level, second }).unwrap().line;
        assert_eq!(bent.small(0, 200), held.paths.small(19, 200));
        assert_ne!(bent.small(0, 200), [0.0; SMALL]);
        let date = play.world.days[21].day.date;
        let (sized, gap) = (true, false);
        let named = adds.line(Wanted::Day { date, sized, gap }).unwrap().line;
        assert!((0..=315).all(|minute| named.small(0, minute) == [0.0; SMALL]));
    });
}
