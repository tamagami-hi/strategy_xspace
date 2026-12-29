use super::*;
use crate::whatif::form::{After, Group, Way};
use crate::whatif::made::{Held, Market, Truth, weekdays};
use crate::whatif::numbers::Learns;
use crate::whatif::times::Times;
use std::collections::BTreeSet;
use time::macros::date;

fn numbers() -> Numbers {
    Numbers {
        learns: Learns::FromTheYearsBefore,
        start_every: 1_800,
        times_every: 1_800,
        least_days: 1,
        least_days_for_two: 2,
        least_days_to_remember: 8,
        redraws: 50,
        coarse: vec![0.0, 1.0],
        drifts: 0,
        finer: false,
        finest: 0.1,
        filled_between: [-1.0, 1.0],
        nodes: (-10..=30).map(|step| f64::from(step) / 10.0).collect(),
        levels: vec![0.0, 0.8, 1.4, 2.0],
        growths: vec![0.0, 0.5],
    }
}

pub(crate) fn cells_alone(day: &Judged, numbers: &Numbers, needed: &Needed) -> DayCells {
    day_cells(day, (numbers, needed), &mut Missed::new(), |_| {})
}

pub(crate) fn market() -> Held {
    let truth = Truth::Height {
        fall: 1.4,
        rise: 0.8,
    };
    Held::of(Market::of(truth, weekdays(date!(2023 - 03 - 01), 4)))
}

pub(crate) fn judged(held: &Held, at: usize) -> Judged {
    let day = held.market.days()[at];
    Judged::read(day, &held.market.frames(&day), &held.known()).unwrap()
}

fn lowest(nodes: &[f64], curve: &[f32]) -> f64 {
    let least = (0..nodes.len()).min_by(|a, b| curve[*a].total_cmp(&curve[*b]));
    nodes[least.unwrap()]
}

const HOUR_AHEAD: Key = Key {
    after: After::Sixty,
    group: Group::OneLeft,
    way: Way::Fall,
};

#[test]
fn a_day_s_cell_is_least_where_the_market_s_own_dial_lies() {
    let held = market();
    let (numbers, needed) = (numbers(), Needed::by(&[Times::alike(2024, (0, 0))]));
    for (at, way, truth) in [(0, Way::Fall, 1.4), (2, Way::Rise, 0.8)] {
        let cells = cells_alone(&judged(&held, at), &numbers, &needed);
        assert!(cells.cells.iter().all(|cell| cell.key.way == way));
        let cell = cells
            .at(
                Key { way, ..HOUR_AHEAD },
                Step {
                    time: 0,
                    drift: 0,
                    bend: None,
                },
            )
            .unwrap();
        let [blend, height, slope] = &cell.curves;
        let found = lowest(&numbers.nodes, height);
        assert!((found - truth).abs() < 0.21, "{way:?}: {found}");
        let error = |curve: &[f32], dial: f64| curve[(dial * 10.0 + 10.0).round() as usize];
        assert!(error(height, truth) < 0.5 * error(height, 0.0));
        assert_eq!(error(blend, 0.0), error(height, 0.0));
        assert_eq!(error(slope, 0.0), error(height, 0.0));
        assert!(error(slope, truth) != error(height, truth));
        let [_, grown, _] = &cell.grown;
        let level = |level: usize| grown[level * numbers.growths.len()];
        assert!((level(1) - error(height, 0.8)).abs() < 1e-5);
        assert!((level(2) - error(height, 1.4)).abs() < 1e-5);
        assert_ne!(grown[3], level(1));
    }
}

#[test]
fn nothing_priced_in_the_last_thirty_minutes_of_an_expiry_day_makes_a_dial() {
    let held = market();
    let day = held.market.days()[1];
    let needed = Needed::by(&[Times::alike(2024, (0, 0))]);
    let cells = |frames: &[crate::candles::chain::ChainFrame]| {
        let judged = Judged::read(day, frames, &held.known()).unwrap();
        cells_alone(&judged, &numbers(), &needed).cells
    };
    let whole = held.market.frames(&day);
    let mut late = whole.clone();
    for frame in late.iter_mut().skip(344) {
        for cell in frame.calls.iter_mut().chain(&mut frame.puts) {
            cell.close *= 3;
        }
    }
    assert!(cells(&whole) == cells(&late));
    let mut before = whole.clone();
    before[274].puts.iter_mut().for_each(|put| put.close *= 3);
    assert!(cells(&whole) != cells(&before), "14:50's prices do");
}

#[test]
fn a_dial_that_grows_is_read_from_the_same_curve_at_the_move_s_own_dial() {
    let nodes = [0.0, 1.0, 3.0];
    let curve = [4.0, 2.0, 6.0];
    let at = |dial| Between::of(&nodes, dial).on(&curve);
    assert_eq!((at(0.0), at(0.5), at(2.0)), (4.0, 3.0, 4.0));
    assert_eq!((at(-1.0), at(4.0)), (6.0, 8.0));
}

#[test]
fn a_day_has_a_cell_for_every_time_dial_and_drift_that_some_year_needs_and_reads_its_smile_by_them()
{
    let held = market();
    let day = judged(&held, 0);
    let years = [
        Times::alike(2024, (0, 0)),
        Times::alike(2025, (7, 0)),
        Times::alike(2026, (0, 0)),
        Times::alike(2027, (7, -20)),
    ];
    let needed = Needed::by(&years);
    let step = |time, drift| Step {
        time,
        drift,
        bend: None,
    };
    let steps = [step(0, 0), step(7, -20), step(7, 0)];
    let every: Vec<Step> = needed.from(2023, HOUR_AHEAD).collect();
    assert_eq!(every, steps);
    let cells = cells_alone(&day, &numbers(), &needed);
    let of = |step| cells.at(HOUR_AHEAD, step);
    let [keeps_shape, falling, between] = steps.map(|step| of(step).unwrap());
    assert_eq!([keeps_shape, falling, between].map(|cell| cell.step), steps);
    assert_ne!(keeps_shape.curves, between.curves);
    assert_ne!(falling.curves, between.curves);
    assert_eq!((of(step(3, 0)), of(step(0, -20))), (None, None));
    let alone = cells_alone(&day, &numbers(), &Needed::by(&years[1..2]));
    assert_eq!(alone.at(HOUR_AHEAD, steps[2]), Some(between));
    assert_eq!(alone.at(HOUR_AHEAD, steps[0]), None);
}

#[test]
fn a_day_keeps_cells_for_the_pairs_of_its_own_year_and_of_the_years_after_it_alone() {
    let held = market();
    let day = judged(&held, 0);
    let steps = |years: &[Times]| {
        let cells = cells_alone(&day, &numbers(), &Needed::by(years)).cells;
        let steps = cells.iter().map(|cell| (cell.step.time, cell.step.drift));
        steps.collect::<BTreeSet<(usize, i32)>>()
    };
    let mut years = vec![
        Times::alike(2022, (0, 0)),
        Times::alike(2023, (7, 0)),
        Times::alike(2024, (7, -20)),
    ];
    assert_eq!(
        steps(&years),
        BTreeSet::from([(7, 0), (7, -20)]),
        "a month reads the days of its own year before it"
    );
    years.push(Times::alike(2025, (0, 0)));
    assert_eq!(steps(&years), BTreeSet::from([(0, 0), (7, 0), (7, -20)]));
}

#[test]
fn what_is_missed_at_every_dial_in_one_go_is_what_each_dial_s_own_rule_misses() {
    let held = market();
    let day = judged(&held, 0);
    let (alone, answers) = (
        Alone {
            time: 0.3,
            drift: 0.2,
            bend: None,
        },
        [-0.4, 0.0, 0.55, 1.0, 2.5],
    );
    let mut seen = 0;
    day.each_pair(900, &mut Missed::new(), |pair| {
        for contract in &pair.contracts {
            for shape in Shape::ALL {
                let mut sums = [0.25; 5];
                add_missed(&mut sums, contract, (shape, alone), &answers);
                let one = |answer: f64| {
                    let rule = shape.timed(alone, answer);
                    0.25 + (priced(contract, rule) - contract.real).abs()
                };
                let each = answers.map(one);
                let off = sums
                    .iter()
                    .zip(&each)
                    .map(|(one, other)| (one - other).abs());
                assert!(off.fold(0.0, f64::max) < 1e-10, "{sums:?} {each:?}");
                seen += usize::from(each[0] != each[4]);
            }
        }
    });
    assert!(seen > 1_000, "{seen}");
}
