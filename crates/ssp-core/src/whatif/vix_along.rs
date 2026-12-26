use crate::whatif::behind::Behind;
use crate::whatif::paths::Paths;

pub fn vix_along(paths: &Paths, behind: &Behind, minute: usize) -> Vec<f32> {
    let until = paths.from + minute;
    let mut changed = vec![0.0_f64; paths.count];
    for drawn in &paths.runs {
        let (from, to) = (drawn.run.from, drawn.run.to.min(until));
        if from >= to {
            break;
        }
        let each = behind.lenders(drawn.run).iter().map(|then| {
            let walk = behind.walk(then);
            let ends = walk.vix(from).zip(walk.vix(to));
            ends.map_or(f64::NAN, |(then, now)| (now / then).ln())
        });
        let each: Vec<f64> = each.collect();
        for (changed, day) in changed.iter_mut().zip(&drawn.taken) {
            *changed += each[*day as usize];
        }
    }
    changed.into_iter().map(|changed| changed as f32).collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/vix_along.rs"]
mod tests;
