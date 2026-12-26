use super::*;
use crate::whatif::form::{After, Group, Way};
use crate::whatif::made::{Held, Market, Truth, weekdays};
use time::macros::date;

fn numbers() -> Numbers {
    Numbers {
        start_every: 1_800,
        least_days: 1,
        redraws: 50,
        nodes: (-10..=30).map(|step| f64::from(step) / 10.0).collect(),
        levels: vec![0.0, 0.8, 1.4, 2.0],
        growths: vec![0.0, 0.5],
    }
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
    let numbers = numbers();
    for (at, way, truth) in [(0, Way::Fall, 1.4), (2, Way::Rise, 0.8)] {
        let cells = day_cells(&judged(&held, at), &numbers);
        assert!(cells.cells.iter().all(|cell| cell.key.way == way));
        let cell = cells.at(Key { way, ..HOUR_AHEAD }).unwrap();
        let [blend, height] = &cell.curves;
        let found = lowest(&numbers.nodes, height);
        assert!((found - truth).abs() < 0.21, "{way:?}: {found}");
        let error = |curve: &[f32], dial: f64| curve[(dial * 10.0 + 10.0).round() as usize];
        assert!(error(height, truth) < 0.5 * error(height, 0.0));
        assert_eq!(error(blend, 0.0), error(height, 0.0));
        let [_, grown] = &cell.grown;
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
    let cells = |frames: &[crate::candles::chain::ChainFrame]| {
        let judged = Judged::read(day, frames, &held.known()).unwrap();
        day_cells(&judged, &numbers()).cells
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
    let at = |dial| read(&nodes, &curve, dial);
    assert_eq!((at(0.0), at(0.5), at(2.0)), (4.0, 3.0, 4.0));
    assert_eq!((at(-1.0), at(4.0)), (6.0, 8.0));
}
