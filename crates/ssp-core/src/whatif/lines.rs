use crate::whatif::cloud::{Columns, Edges};

const HOUR: usize = 60;

pub fn nearest(columns: &Columns<'_>, edges: &Edges) -> [usize; 3] {
    [&edges.lower, &edges.middle, &edges.upper].map(|wanted| nearest_to(columns, edges, wanted))
}

fn nearest_to(columns: &Columns<'_>, edges: &Edges, wanted: &[f32]) -> usize {
    let mut away = vec![0.0_f64; columns.paths()];
    let mut stood = vec![f32::NAN; columns.paths()];
    let mut half = 0.0;
    let width = edges.upper.iter().zip(&edges.lower);
    let halves = width.map(|(upper, lower)| f64::from(upper - lower) / 2.0);
    for (minute, (width, wanted)) in halves.zip(wanted).enumerate() {
        if !width.is_nan() {
            half = width;
        }
        let paths = away.iter_mut().zip(&mut stood);
        for ((away, stood), value) in paths.zip(columns.at(minute)) {
            if !value.is_nan() {
                *stood = *value;
            }
            if half > 0.0 && !wanted.is_nan() {
                *away += f64::from((*stood - wanted).abs()) / half;
            }
        }
    }
    let nan_last = |away: &f64| if away.is_nan() { f64::INFINITY } else { *away };
    let least = (0..away.len()).min_by(|a, b| nan_last(&away[*a]).total_cmp(&nan_last(&away[*b])));
    least.unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reached {
    pub level: f32,
    pub minute: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row {
    pub start: f32,
    pub close: f32,
    pub lowest: Reached,
    pub highest: Reached,
    pub within_an_hour: f32,
    pub ended: Option<usize>,
}

pub fn row(levels: &[f32]) -> Option<Row> {
    let known: Vec<Reached> = levels
        .iter()
        .enumerate()
        .filter(|(_, level)| !level.is_nan())
        .map(|(minute, level)| Reached {
            level: *level,
            minute,
        })
        .collect();
    let (first, last) = (known.first()?, known.last()?);
    let least = known.iter().min_by(|a, b| a.level.total_cmp(&b.level))?;
    let most = known
        .iter()
        .rev()
        .max_by(|a, b| a.level.total_cmp(&b.level))?;
    let mut largest = 0.0_f32;
    for (at, then) in known.iter().enumerate() {
        let hour = known[at..].iter();
        for now in hour.take_while(|now| now.minute <= then.minute + HOUR) {
            let moved = now.level - then.level;
            if moved.abs() > largest.abs() {
                largest = moved;
            }
        }
    }
    Some(Row {
        start: first.level,
        close: last.level,
        lowest: *least,
        highest: *most,
        within_an_hour: largest,
        ended: (last.minute + 1 < levels.len()).then_some(last.minute),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/lines.rs"]
mod tests;
