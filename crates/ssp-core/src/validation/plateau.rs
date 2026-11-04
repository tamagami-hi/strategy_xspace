use crate::metrics::objective::Direction;
use crate::metrics::stats::tail::quantile;
use serde::Serialize;

const MIDDLE: f64 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub struct Cell {
    pub coordinates: Vec<usize>,
    pub objective: f64,
    pub net_pnl: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Plateau {
    pub value: f64,
    pub neighbours: usize,
    pub possible: usize,
    pub median: f64,
    pub median_ratio: Option<f64>,
    pub positive_share: f64,
    pub worst: f64,
}

fn is_neighbour(one: &[usize], other: &[usize]) -> bool {
    let near = one.iter().zip(other).all(|(a, b)| a.abs_diff(*b) <= 1);
    near && one != other
}

fn possible(at: &[usize], steps: &[usize]) -> usize {
    let reach = |(place, step): (&usize, &usize)| {
        let last = (place + 1).min(step.saturating_sub(1));
        last + 1 - place.saturating_sub(1)
    };
    at.iter().zip(steps).map(reach).product::<usize>() - 1
}

pub fn plateau(
    cells: &[Cell],
    best: usize,
    steps: &[usize],
    direction: Direction,
) -> Option<Plateau> {
    let chosen = cells.get(best)?;
    if cells
        .iter()
        .any(|cell| cell.coordinates.len() != steps.len())
    {
        return None;
    }
    let is_near = |cell: &&Cell| is_neighbour(&cell.coordinates, &chosen.coordinates);
    let near: Vec<&Cell> = cells.iter().filter(is_near).collect();
    let mut values: Vec<f64> = near.iter().map(|cell| cell.objective).collect();
    values.sort_by(f64::total_cmp);
    let median = quantile(&values, MIDDLE)?;
    let positive = near.iter().filter(|cell| cell.net_pnl > 0.0).count();
    let worst = match direction {
        Direction::Maximise => values.first(),
        Direction::Minimise => values.last(),
    };
    Some(Plateau {
        value: chosen.objective,
        neighbours: near.len(),
        possible: possible(&chosen.coordinates, steps),
        median,
        median_ratio: (chosen.objective != 0.0).then(|| median / chosen.objective),
        positive_share: positive as f64 / near.len() as f64,
        worst: *worst?,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/plateau.rs"]
mod tests;
