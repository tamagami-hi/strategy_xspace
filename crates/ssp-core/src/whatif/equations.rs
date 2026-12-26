const NOTHING_TELLS_THEM_APART: f64 = 1e-9;

pub(super) fn solved(mut rows: Vec<Vec<f64>>) -> Option<Vec<f64>> {
    let unknown = rows.len();
    let sizes = rows.iter().flat_map(|row| &row[..unknown]);
    let largest = sizes.fold(0.0, |most: f64, value| most.max(value.abs()));
    for at in 0..unknown {
        let size = |row: &usize| rows[*row][at].abs();
        let lead = (at..unknown).max_by(|a, b| size(a).total_cmp(&size(b)))?;
        rows.swap(at, lead);
        let lead = rows[at].clone();
        if lead[at].abs() <= NOTHING_TELLS_THEM_APART * largest {
            return None;
        }
        for (_, row) in rows.iter_mut().enumerate().filter(|(row, _)| *row != at) {
            let times = row[at] / lead[at];
            for (value, lead) in row.iter_mut().zip(&lead) {
                *value -= times * lead;
            }
        }
    }
    let found = rows.iter().enumerate();
    Some(found.map(|(at, row)| row[unknown] / row[at]).collect())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/equations.rs"]
mod tests;
