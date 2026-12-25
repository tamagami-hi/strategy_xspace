use super::*;
use crate::whatif::cells::day_cells;
use crate::whatif::form::{After, Way};
use crate::whatif::judge::Judged;
use crate::whatif::made::{Held, Market, Truth, weekdays};
use std::sync::OnceLock;
use time::Date;
use time::macros::date;

pub(crate) fn small() -> Numbers {
    Numbers {
        start_every: 2_700,
        least_days: 5,
        redraws: 200,
        nodes: (-5..=15).map(|step| f64::from(step) / 5.0).collect(),
        levels: (-2..=6).map(|step| f64::from(step) / 2.0).collect(),
        growths: vec![-0.5, -0.25, 0.0, 0.25, 0.5],
    }
}

pub(crate) fn years() -> Vec<Date> {
    [
        date!(2019 - 09 - 02),
        date!(2020 - 03 - 02),
        date!(2021 - 03 - 01),
    ]
    .into_iter()
    .flat_map(|from| weekdays(from, 24))
    .collect()
}

pub(crate) fn cells_of(truth: Truth, numbers: &Numbers) -> Vec<DayCells> {
    let held = Held::of(Market::of(truth, years()));
    spread(4, &held.market.days(), |day| {
        let judged = Judged::read(*day, &held.market.frames(day), &held.known()).unwrap();
        day_cells(&judged, numbers)
    })
}

fn known_market() -> &'static [DayCells] {
    static CELLS: OnceLock<Vec<DayCells>> = OnceLock::new();
    CELLS.get_or_init(|| {
        let truth = Truth::Height {
            fall: 1.4,
            rise: 0.8,
        };
        cells_of(truth, &small())
    })
}

pub(crate) fn known_rules() -> &'static [YearRule] {
    static RULES: OnceLock<Vec<YearRule>> = OnceLock::new();
    RULES.get_or_init(|| {
        (2019..=2022)
            .map(|year| make_year(known_market(), year, &small(), Ranges::Drawn, 4))
            .collect()
    })
}

const ONE: Form = Form {
    shape: Shape::Height,
    kind: Kind::One,
};

fn key(after: After, group: Group, way: Way) -> Key {
    Key { after, group, way }
}

fn dial(made: &Made) -> f64 {
    match made.dial {
        Dial::One { dial } => dial,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_making_finds_the_market_s_own_dials_for_falls_and_rises_within_their_ranges() {
    let rule = make_year(known_market(), 2021, &small(), Ranges::Drawn, 4);
    for (way, truth) in [(Way::Fall, 1.4), (Way::Rise, 0.8)] {
        for group in [Group::ExpiryDay, Group::OneLeft] {
            let made = rule.at(ONE, key(After::Sixty, group, way)).unwrap();
            assert_eq!((made.days, made.from), (12, group));
            let [low, high] = made.ranges[0];
            assert!(
                low - 1e-9 <= truth && truth <= high + 1e-9,
                "{way:?} {group:?}: {made:?}"
            );
            assert!((dial(made) - truth).abs() < 0.21, "{way:?}: {made:?}");
            assert!(made.inside);
        }
    }
}

#[test]
fn a_tested_year_s_own_days_and_later_ones_never_enter_its_rule() {
    let clean = make_year(known_market(), 2020, &small(), Ranges::Drawn, 4);
    let mut spoilt = known_market().to_vec();
    for day in spoilt.iter_mut().filter(|day| day.date.year() >= 2020) {
        for cell in &mut day.cells {
            for curve in cell.curves.iter_mut().chain(&mut cell.grown) {
                curve.reverse();
                curve[0] = -1_000.0;
            }
        }
    }
    assert_eq!(make_year(&spoilt, 2020, &small(), Ranges::Drawn, 4), clean);
    assert_ne!(
        make_year(&spoilt, 2021, &small(), Ranges::Drawn, 4),
        make_year(known_market(), 2021, &small(), Ranges::Drawn, 4)
    );
    assert!(make_year(known_market(), 2019, &small(), Ranges::None, 1).is_empty());
}

#[test]
fn a_market_whose_smile_only_moves_with_the_index_makes_a_dial_of_nothing() {
    let cells = cells_of(Truth::Moves, &small());
    let rule = make_year(&cells, 2021, &small(), Ranges::None, 4);
    for way in Way::ALL {
        let made = rule
            .at(ONE, key(After::Sixty, Group::OneLeft, way))
            .unwrap();
        assert!(dial(made).abs() < 0.21, "{way:?}: {made:?}");
    }
    let ruled = Ruled {
        form: ONE,
        rule: &rule,
    };
    let of = |group| ruled.dial(key(After::Sixty, group, Way::Fall));
    assert_eq!(ruled.shape(), Shape::Height);
    assert!(of(Group::OneLeft).is_some());
    assert_eq!(of(Group::OneLeft).map(|dial| dial.at(12.0, 1.0)), Some(0.0));
}

#[test]
fn the_rule_is_the_same_on_one_thread_and_on_three() {
    let by = |threads| make_year(known_market(), 2021, &small(), Ranges::Drawn, threads);
    assert_eq!(by(1), by(3));
}

fn curve(values: &[f64], at: f64) -> Vec<f32> {
    values
        .iter()
        .map(|value| (value - at).abs() as f32)
        .collect()
}

fn known(at: usize, vix: f64, group: Group, usual_days: f64, truth: f64) -> DayCells {
    let numbers = small();
    let grown: Vec<f32> = numbers
        .levels
        .iter()
        .flat_map(|level| {
            let growths = numbers.growths.iter();
            growths.map(move |growth| (level + growth * usual_days - truth).abs() as f32)
        })
        .collect();
    let nodes = curve(&numbers.nodes, truth);
    DayCells {
        date: weekdays(date!(2019 - 01 - 01), at + 1)[at],
        vix,
        cells: vec![Cell {
            key: key(After::Close, group, Way::Fall),
            curves: [nodes.clone(), nodes],
            grown: [grown.clone(), grown],
        }],
    }
}

#[test]
fn a_calm_and_a_nervous_dial_part_at_the_median_vix_of_their_making_days() {
    let form = Form {
        kind: Kind::CalmAndNervous,
        ..ONE
    };
    let days: Vec<DayCells> = (0..12)
        .map(|at| {
            let vix = 10.0 + at as f64;
            let truth = if vix <= 15.0 { 0.4 } else { 2.0 };
            known(at, vix, Group::OneLeft, 1.0, truth)
        })
        .collect();
    let at = key(After::Close, Group::OneLeft, Way::Fall);
    let rule = make_year(&days, 2020, &small(), Ranges::Drawn, 1);
    let made = rule.at(form, at).unwrap();
    assert_eq!(
        made.dial,
        Dial::CalmAndNervous {
            vix_limit: 15.0,
            calm: 0.4,
            nervous: 2.0
        }
    );
    assert_eq!(made.ranges, [[0.4, 0.4], [2.0, 2.0]]);
    let few = make_year(
        &days[2..],
        2020,
        &Numbers {
            least_days: 6,
            ..small()
        },
        Ranges::None,
        1,
    );
    assert!(matches!(few.at(form, at).unwrap().dial, Dial::One { .. }));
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
    let rule = make_year(&days, 2020, &small(), Ranges::Drawn, 1);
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
        make_year(&days, 2020, &numbers, Ranges::None, 1)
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
