use super::*;
use crate::whatif::alone::{Needed, Step};
use crate::whatif::cells::tests::cells_alone;
use crate::whatif::form::{After, Way};
use crate::whatif::judge::Judged;
use crate::whatif::made::{Held, Market, Truth, weekdays};
use crate::whatif::numbers::Learns;
use std::sync::OnceLock;
use time::Date;
use time::macros::date;

fn make_year(
    days: &[DayCells],
    times: &Times,
    numbers: &Numbers,
    ranges: Ranges,
    threads: usize,
) -> YearRule {
    let making = Making {
        days,
        times,
        numbers,
        ranges,
        threads,
    };
    making.year(|_| Memory::AllAlike)
}

pub(crate) fn small() -> Numbers {
    Numbers {
        learns: Learns::FromTheYearsBefore,
        start_every: 2_700,
        times_every: 2_700,
        least_days: 5,
        least_days_for_two: 10,
        least_days_to_remember: 8,
        redraws: 200,
        coarse: vec![-1.0, 0.0, 0.5, 1.0, 1.5, 2.0, 3.0],
        drifts: 0,
        finer: false,
        finest: 0.2,
        filled_between: [-1.0, 1.0],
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
    let needed = Needed::by(&[at_nothing(2023)]);
    spread(4, &held.market.days(), |day| {
        let judged = Judged::read(*day, &held.market.frames(day), &held.known()).unwrap();
        cells_alone(&judged, numbers, &needed)
    })
}

pub(super) fn at_nothing(year: i32) -> Times {
    Times::alike(year, (0, 0))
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
            .map(|year| {
                make_year(
                    known_market(),
                    &at_nothing(year),
                    &small(),
                    Ranges::Drawn,
                    4,
                )
            })
            .collect()
    })
}

pub(super) const ONE: Form = Form {
    shape: Shape::Height,
    kind: Kind::One,
};

pub(super) fn key(after: After, group: Group, way: Way) -> Key {
    Key { after, group, way }
}

pub(super) fn dial(made: &Made) -> f64 {
    match made.dial {
        Dial::One { dial } => dial,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_making_finds_the_market_s_own_dials_for_falls_and_rises_within_their_ranges() {
    let rule = make_year(
        known_market(),
        &at_nothing(2021),
        &small(),
        Ranges::Drawn,
        4,
    );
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
    let clean = make_year(
        known_market(),
        &at_nothing(2020),
        &small(),
        Ranges::Drawn,
        4,
    );
    let mut spoilt = known_market().to_vec();
    for day in spoilt.iter_mut().filter(|day| day.date.year() >= 2020) {
        for cell in &mut day.cells {
            for curve in cell.curves.iter_mut().chain(&mut cell.grown) {
                curve.reverse();
                curve[0] = -1_000.0;
            }
        }
    }
    assert_eq!(
        make_year(&spoilt, &at_nothing(2020), &small(), Ranges::Drawn, 4),
        clean
    );
    assert_ne!(
        make_year(&spoilt, &at_nothing(2021), &small(), Ranges::Drawn, 4),
        make_year(
            known_market(),
            &at_nothing(2021),
            &small(),
            Ranges::Drawn,
            4
        )
    );
    assert!(make_year(known_market(), &at_nothing(2019), &small(), Ranges::None, 1).is_empty());
}

#[test]
fn a_market_whose_smile_only_moves_with_the_index_makes_a_dial_of_nothing() {
    let cells = cells_of(Truth::Moves, &small());
    let rule = make_year(&cells, &at_nothing(2021), &small(), Ranges::None, 4);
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
    let at = key(After::Sixty, Group::OneLeft, Way::Fall);
    assert_eq!(
        ruled.rule(at, 60.0, 12.0, 1.0),
        Some(Shape::Height.timed(Alone::NOTHING, 0.0))
    );
}

#[test]
fn the_rule_is_the_same_on_one_thread_and_on_three() {
    let by = |threads| {
        make_year(
            known_market(),
            &at_nothing(2021),
            &small(),
            Ranges::Drawn,
            threads,
        )
    };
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
            step: Step {
                time: 0,
                drift: 0,
                bend: None,
            },
            curves: [nodes.clone(), nodes.clone(), nodes],
            grown: [grown.clone(), grown.clone(), grown],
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
    let rule = make_year(&days, &at_nothing(2020), &small(), Ranges::Drawn, 1);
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
        &at_nothing(2020),
        &Numbers {
            least_days_for_two: 11,
            ..small()
        },
        Ranges::None,
        1,
    );
    assert!(matches!(few.at(form, at).unwrap().dial, Dial::One { .. }));
}

pub(crate) const BESIDE: Step = Step {
    time: 4,
    drift: 30,
    bend: None,
};

pub(crate) fn beside(step: Step) -> YearRule {
    let days = two_steps_a_day();
    let times = Times::alike(2020, (step.time, step.drift));
    make_year(&days, &times, &small(), Ranges::None, 1)
}

fn two_steps_a_day() -> Vec<DayCells> {
    (0..8)
        .map(|at| {
            let mut day = known(at, 12.0, Group::OneLeft, 1.0, 0.6);
            let other = known(at, 12.0, Group::OneLeft, 1.0, 1.4).cells;
            day.cells.extend(other.into_iter().map(|cell| Cell {
                step: BESIDE,
                ..cell
            }));
            day
        })
        .collect()
}

#[test]
fn a_dial_is_made_from_the_cells_of_its_year_s_time_dial_and_drift_and_names_both() {
    let at = key(After::Close, Group::OneLeft, Way::Fall);
    for (step, truth) in [
        (
            Step {
                time: 0,
                drift: 0,
                bend: None,
            },
            0.6,
        ),
        (BESIDE, 1.4),
    ] {
        let rule = beside(step);
        let made = rule.at(ONE, at).unwrap();
        assert_eq!((dial(made), made.time.step), (truth, step));
        let ruled = Ruled {
            form: ONE,
            rule: &rule,
        };
        assert_eq!(ruled.alone(at), Some(step.alone()));
    }
    for other in [(9, 0), (4, 0), (0, 30)] {
        let (time, drift) = other;
        assert!(
            beside(Step {
                time,
                drift,
                bend: None
            })
            .is_empty()
        );
    }
}

#[test]
fn a_form_with_two_dials_asks_its_own_group_s_one_dial_before_any_neighbour() {
    let mut days: Vec<DayCells> = (0..12)
        .map(|at| known(at, 10.0 + at as f64, Group::More, 1.0, 1.4))
        .collect();
    days.extend((12..19).map(|at| known(at, 12.0, Group::OneLeft, 1.0, 0.6)));
    let rule = make_year(&days, &at_nothing(2020), &small(), Ranges::None, 1);
    for kind in [Kind::CalmAndNervous, Kind::GrowsWithTheMove] {
        let form = Form { kind, ..ONE };
        let at = |group| rule.at(form, key(After::Close, group, Way::Fall)).unwrap();
        let own = at(Group::OneLeft);
        assert_eq!((own.from, own.days), (Group::OneLeft, 7), "{kind:?}");
        assert_eq!(own.dial, Dial::One { dial: 0.6 });
        assert_eq!(at(Group::ExpiryDay).dial, Dial::One { dial: 0.6 });
        let further = at(Group::More);
        assert_eq!((further.from, further.days), (Group::More, 12));
        assert!(!matches!(further.dial, Dial::One { .. }), "{kind:?}");
    }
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
    let rule = make_year(&days, &at_nothing(2020), &small(), Ranges::Drawn, 1);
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
        make_year(&days, &at_nothing(2020), &numbers, Ranges::None, 1)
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
