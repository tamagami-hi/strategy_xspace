use std::f64::consts::TAU;

const HARMONICS: usize = 3;
const TERMS: usize = 1 + 2 * HARMONICS;

type System = [[f64; TERMS + 1]; TERMS];

pub(crate) fn move_between(before: f64, now: f64) -> Option<f64> {
    (before > 0.0 && now > 0.0).then(|| (now / before).ln().abs())
}

fn moved(values: &[Option<f64>], minute: usize) -> Option<f64> {
    let before = (*values.get(minute.checked_sub(1)?)?)?;
    move_between(before, (*values.get(minute)?)?)
}

fn mean_move(days: &[Vec<Option<f64>>], minute: usize) -> Option<f64> {
    let total: f64 = days
        .iter()
        .map(|day| moved(day, minute))
        .sum::<Option<f64>>()?;
    Some(total / days.len() as f64)
}

fn terms(minute: usize, minutes: usize) -> [f64; TERMS] {
    let angle = TAU * minute as f64 / minutes as f64;
    std::array::from_fn(|term| {
        let harmonic = term.div_ceil(2) as f64;
        match term {
            0 => 1.0,
            odd if odd % 2 == 1 => (angle * harmonic).cos(),
            _ => (angle * harmonic).sin(),
        }
    })
}

fn normal_equations(points: &[(usize, f64)], minutes: usize) -> System {
    let mut system = [[0.0; TERMS + 1]; TERMS];
    for (minute, target) in points {
        let row = terms(*minute, minutes);
        for (equation, x) in system.iter_mut().zip(row) {
            for (cell, y) in equation.iter_mut().zip(row) {
                *cell += x * y;
            }
            equation[TERMS] += x * target;
        }
    }
    system
}

fn eliminate(mut system: System) -> Option<[f64; TERMS]> {
    for column in 0..TERMS {
        let pivot = (column..TERMS).max_by(|a, b| {
            system[*a][column]
                .abs()
                .total_cmp(&system[*b][column].abs())
        })?;
        if system[pivot][column] == 0.0 {
            return None;
        }
        system.swap(column, pivot);
        let lead = system[column];
        for equation in system.iter_mut().skip(column + 1) {
            let factor = equation[column] / lead[column];
            for (cell, above) in equation.iter_mut().zip(lead).skip(column) {
                *cell -= factor * above;
            }
        }
    }
    let mut fitted = [0.0; TERMS];
    for row in (0..TERMS).rev() {
        let known: f64 = (row + 1..TERMS).map(|k| system[row][k] * fitted[k]).sum();
        fitted[row] = (system[row][TERMS] - known) / system[row][row];
    }
    fitted
        .iter()
        .all(|value| value.is_finite())
        .then_some(fitted)
}

pub(crate) fn profile(days: &[Vec<Option<f64>>], minutes: usize) -> Option<Vec<f64>> {
    if days.is_empty() {
        return None;
    }
    let points: Vec<(usize, f64)> = (1..minutes)
        .filter_map(|minute| {
            let mean = mean_move(days, minute).filter(|mean| *mean > 0.0)?;
            Some((minute, mean.ln()))
        })
        .collect();
    if points.len() < TERMS {
        return None;
    }
    let fitted = eliminate(normal_equations(&points, minutes))?;
    let at = |minute| -> f64 {
        let row = terms(minute, minutes);
        row.iter().zip(&fitted).map(|(x, beta)| x * beta).sum()
    };
    Some((0..minutes).map(|minute| at(minute).exp()).collect())
}
