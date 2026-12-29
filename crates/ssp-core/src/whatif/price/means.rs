use super::Minute;
use crate::whatif::average::Settling;
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::paths::Paths;

pub(super) fn means(
    known: &Known,
    paths: &Paths,
    minutes: &[Minute],
) -> Result<Vec<f32>, NotKnown> {
    let count = paths.count;
    let mut means = vec![0.0_f32; count * minutes.len()];
    let mut sums = vec![0.0_f64; count];
    let mut summed = 0_usize;
    for (at, minute) in minutes.iter().enumerate() {
        let Some((_, passed)) = minute.settling else {
            continue;
        };
        if at == 0 {
            let Settling::Part { mean, .. } = known.moment().settling else {
                return Err(NotKnown::NoIndex);
            };
            sums.fill(mean * passed as f64);
        } else {
            for (sum, spot) in sums.iter_mut().zip(paths.spot(at)) {
                *sum += f64::from(*spot);
            }
        }
        summed = summed.max(passed);
        for (mean, sum) in means[at * count..].iter_mut().zip(&sums) {
            *mean = (sum / summed as f64) as f32;
        }
    }
    Ok(means)
}
