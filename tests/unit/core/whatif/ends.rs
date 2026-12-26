use super::*;
use crate::archive::chain::columns::Side;
use crate::whatif::behind::tests::REMEMBERS;
use crate::whatif::form::{Dial, Group, Key};
use crate::whatif::paths::{Dice, paths};
use crate::whatif::price::tests::{Play, play};
use crate::whatif::rule::tests::chosen_with;
use crate::whatif::rule::{ChosenRule, KeyDial, YearDials};

const DICE: Dice = Dice {
    seed: 8,
    paths: 12,
    least_past_days: 1,
};
const TIME: [f64; 2] = [-0.2, 0.3];
const DRIFT: [f64; 2] = [-0.1, 0.25];
const LEVEL: [f64; 2] = [0.4, 1.3];
const GROWTH: [f64; 2] = [-0.2, 0.5];

fn rule(change: impl Fn(&mut KeyDial)) -> ChosenRule {
    let dials = Key::all().map(|key| {
        let mut held = KeyDial {
            key,
            time: 0.1,
            time_range: Some(TIME),
            drift: 0.1,
            drift_range: Some(DRIFT),
            drift_inside: true,
            bend: None,
            dial: Dial::GrowsWithTheMove {
                level: 0.8,
                growth: 0.1,
            },
            ranges: vec![LEVEL, GROWTH],
            days: 40,
            from: Group::OneLeft,
            inside: true,
        };
        change(&mut held);
        held
    });
    chosen_with(vec![YearDials {
        year: 2022,
        dials: dials.collect(),
    }])
}

fn changed() -> Vec<ChosenRule> {
    let mut rules = Vec::new();
    for end in ENDS {
        rules.push(rule(|held| held.time = TIME[end]));
        rules.push(rule(|held| held.drift = DRIFT[end]));
        for (level, growth) in [(LEVEL[end], 0.1), (0.8, GROWTH[end])] {
            rules.push(rule(|held| {
                held.dial = Dial::GrowsWithTheMove { level, growth };
            }));
        }
    }
    rules
}

fn both() -> [Contract; 2] {
    [Side::Call, Side::Put].map(|side| Contract {
        side,
        strike: 25_050.0,
    })
}

#[test]
fn the_ends_are_the_lowest_and_highest_price_with_one_number_at_a_time_moved_and_all_drawn_anew() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let own = rule(|_| {});
    let in_year = own.for_year(2022).unwrap();
    let drawn = paths(&known, &behind, &in_year, DICE).unwrap();
    let others: Vec<(ChosenRule, Paths)> = changed()
        .into_iter()
        .map(|rule| {
            let paths = paths(&known, &behind, &rule.for_year(2022).unwrap(), DICE).unwrap();
            (rule, paths)
        })
        .collect();
    for path in [1, 6, 11] {
        let line = drawn.only(&[path]);
        let ends = Ends::follow((&known, &behind), in_year, &line).unwrap();
        for minute in [0, 25, 160, 315] {
            for legs in [&both()[..1], &both()[1..], &both()[..]] {
                let price = |rule: &ChosenRule, paths: &Paths| {
                    let in_year = rule.for_year(2022).unwrap();
                    let pricer = Pricer::new(&known, &behind, paths, &in_year).unwrap();
                    let at = [pricer.path_at(path, minute)];
                    let prices = legs.iter().map(|leg| pricer.each(*leg, minute, &at)[0]);
                    prices.sum::<f64>()
                };
                let middle = price(&own, &drawn);
                let all = others.iter().map(|(rule, paths)| price(rule, paths));
                let (low, high) = all.fold((middle, middle), |(low, high), price| {
                    (low.min(price), high.max(price))
                });
                let found = ends.at(legs, minute).unwrap();
                assert!((found[0] - low).abs() < 0.02, "{minute}: {found:?} {low}");
                assert!((found[1] - high).abs() < 0.02, "{minute}: {found:?} {high}");
                let apart = found[1] - found[0];
                assert_eq!(apart > 0.05, minute > 0, "{minute}: {apart}");
            }
        }
    }
}

#[test]
fn a_number_without_a_range_and_a_line_that_ended_have_no_ends() {
    let Play { world, today } = play(1);
    let (known, behind) = (world.known(&today, 60), world.behind(today.day, REMEMBERS));
    let mut columns = [known.moment().index as f32, 0.0085, 1.0].map(|value| vec![value; 316]);
    columns[0][40..].fill(f32::NAN);
    let line = Paths::of(60, 1, columns);
    let of = |rule: &ChosenRule, minute: usize| {
        let ends = Ends::follow((&known, &behind), rule.for_year(2022).unwrap(), &line);
        ends.and_then(|ends| ends.at(&both(), minute))
            .err()
            .map(NoEnds::name)
    };
    let own = rule(|_| {});
    assert_eq!(
        [39, 40].map(|minute| of(&own, minute)),
        [None, Some("halted")]
    );
    for without in [
        rule(|held| held.time_range = None),
        rule(|held| held.drift_range = None),
        rule(|held| held.ranges = Vec::new()),
        rule(|held| held.ranges = vec![LEVEL]),
    ] {
        assert_eq!(of(&without, 39), Some("no_range"));
    }
}

#[test]
fn of_a_calm_and_a_nervous_number_each_moves_alone_and_one_number_has_no_second() {
    let calm_and_nervous = rule(|held| {
        held.dial = Dial::CalmAndNervous {
            vix_limit: 14.0,
            calm: 0.8,
            nervous: 1.1,
        };
    });
    let one = rule(|held| {
        held.dial = Dial::One { dial: 0.9 };
        held.ranges = vec![LEVEL];
    });
    let key = Key::all().next().unwrap();
    let of = |rule: &ChosenRule, number: Number| {
        let in_year = rule.for_year(2022).unwrap();
        ENDS.map(|end| {
            let rule = AtAnEnd {
                in_year,
                number,
                end,
            };
            let dial = rule.dial(key).unwrap();
            [10.0, 20.0].map(|vix| dial.at(vix, 0.0))
        })
    };
    assert_eq!(
        of(&calm_and_nervous, Number::First),
        [[0.4, 1.1], [1.3, 1.1]]
    );
    assert_eq!(
        of(&calm_and_nervous, Number::Second),
        [[0.8, -0.2], [0.8, 0.5]]
    );
    assert_eq!(of(&calm_and_nervous, Number::Time), [[0.8, 1.1]; 2]);
    assert_eq!(of(&one, Number::First), [[0.4; 2], [1.3; 2]]);
    assert_eq!(of(&one, Number::Second), [[0.9; 2]; 2]);
}
