use super::curve::ViewPoint;

const KEPT_IN_A_STEP: usize = 10;
pub const FEWEST_POINTS: usize = 2 * KEPT_IN_A_STEP;
pub const MOST_POINTS: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    PartOfDay { steps_per_day: usize },
    Days { days_per_step: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thinning {
    pub points_total: usize,
    pub step: Step,
}

pub fn thinned(points: Vec<ViewPoint>, most: usize) -> (Vec<ViewPoint>, Option<Thinning>) {
    let points_total = points.len();
    if points_total <= most {
        return (points, None);
    }
    let days: Vec<&[ViewPoint]> = points
        .chunk_by(|left, right| left.point.date == right.point.date)
        .collect();
    let steps_in = |room: usize| (room / KEPT_IN_A_STEP).saturating_sub(1).max(1);
    let beside_each_days_end = most
        .checked_sub(days.len())
        .filter(|room| *room >= FEWEST_POINTS);
    let step = match steps_in(most) / days.len() {
        0 => Step::Days {
            days_per_step: days
                .len()
                .div_ceil(steps_in(beside_each_days_end.unwrap_or(most))),
        },
        steps_per_day => Step::PartOfDay { steps_per_day },
    };
    let kept = match step {
        Step::PartOfDay { steps_per_day } => days
            .iter()
            .flat_map(|day| day.chunks(day.len().div_ceil(steps_per_day)))
            .flat_map(|step| marks_of(step, false))
            .collect(),
        Step::Days { days_per_step } => {
            let sizes = days.chunks(days_per_step);
            let sizes = sizes.map(|together| together.iter().map(|day| day.len()).sum());
            split(&points, sizes)
                .flat_map(|step| marks_of(step, beside_each_days_end.is_some()))
                .collect()
        }
    };
    (kept, Some(Thinning { points_total, step }))
}

fn split<'a>(
    points: &'a [ViewPoint],
    sizes: impl Iterator<Item = usize> + 'a,
) -> impl Iterator<Item = &'a [ViewPoint]> + 'a {
    sizes.scan(points, |left, size| {
        let (part, rest) = left.split_at(size);
        *left = rest;
        Some(part)
    })
}

fn marks_of(step: &[ViewPoint], each_days_end: bool) -> impl Iterator<Item = ViewPoint> + '_ {
    step.chunk_by(|left, right| left.equity.is_some() == right.equity.is_some())
        .flat_map(move |part| {
            let mut kept = vec![0, part.len() - 1];
            for value in [equity, realised, unrealised, open_positions] {
                kept.extend(lowest_and_highest(part, value));
            }
            if each_days_end {
                let ends = part.windows(2).enumerate();
                let ends = ends.filter(|(_, pair)| pair[0].point.date != pair[1].point.date);
                kept.extend(ends.map(|(at, _)| at));
            }
            kept.sort_unstable();
            kept.dedup();
            kept.into_iter().map(|at| part[at])
        })
}

fn lowest_and_highest(
    part: &[ViewPoint],
    value: impl Fn(&ViewPoint) -> Option<i64>,
) -> impl Iterator<Item = usize> {
    let known = |(at, point): (usize, &ViewPoint)| value(point).map(|value| (at, value));
    let lowest = part.iter().enumerate().filter_map(known);
    let lowest = lowest.min_by_key(|(at, value)| (*value, *at));
    let highest = part.iter().enumerate().filter_map(known);
    let highest = highest.max_by_key(|(at, value)| (*value, std::cmp::Reverse(*at)));
    lowest.into_iter().chain(highest).map(|(at, _)| at)
}

fn equity(viewed: &ViewPoint) -> Option<i64> {
    viewed.equity
}

fn realised(viewed: &ViewPoint) -> Option<i64> {
    Some(viewed.point.realised)
}

fn unrealised(viewed: &ViewPoint) -> Option<i64> {
    Some(viewed.point.unrealised)
}

fn open_positions(viewed: &ViewPoint) -> Option<i64> {
    Some(i64::from(viewed.point.open_positions))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/thin.rs"]
mod tests;
