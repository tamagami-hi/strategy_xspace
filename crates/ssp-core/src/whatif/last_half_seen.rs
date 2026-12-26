use crate::whatif::judging::Start;
use crate::whatif::played::PlayedDay;
use crate::whatif::redraw::{drawn, middle_90};
use serde_json::{Value, json};
use time::Date;

pub const HALF_START: usize = 345;
const REDRAWS: usize = 2_000;
const SEED: u64 = 0x5E34_2026_1229;
const LEAST_DAYS: usize = 20;
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, PartialEq)]
pub struct HalfSeen {
    pub date: Date,
    pub real: f64,
    pub drawn: f64,
    pub livelier: f64,
}

fn size(minutes: usize, level: impl Fn(usize) -> f64) -> f64 {
    let squares = (1..minutes).map(|at| (level(at) / level(at - 1)).ln().powi(2));
    squares.sum::<f64>().sqrt()
}

pub fn half_seen<D: PlayedDay>(start: &Start<'_, D>) -> Option<HalfSeen> {
    let half = start.behind.last_half.as_ref()?;
    let (paths, way) = (start.paths, start.way.column());
    let minutes = paths.minutes();
    let until = (half.from, start.behind.close());
    let vix = start.known.india_vix()? / PERCENT;
    let usual = start.behind.usual(vix, until);
    let spots = paths.spots();
    let each = (0..spots.paths()).map(|path| size(minutes, |at| f64::from(spots.at(at)[path])));
    let each: Vec<f64> = each.filter(|size| size.is_finite()).collect();
    let real = size(minutes, |at| f64::from(way.at(at)[0]));
    (real.is_finite() && paths.from == half.from && !each.is_empty()).then(|| HalfSeen {
        date: start.known.date(),
        real: real / usual,
        drawn: each.iter().sum::<f64>() / each.len() as f64 / usual,
        livelier: half.livelier,
    })
}

fn over(days: &[HalfSeen], counts: &[u32], drawn: impl Fn(&HalfSeen) -> f64) -> f64 {
    let sum = |of: &dyn Fn(&HalfSeen) -> f64| {
        let days = days.iter().zip(counts);
        days.map(|(day, count)| f64::from(*count) * of(day))
            .sum::<f64>()
    };
    sum(&|day| day.real) / sum(&drawn)
}

pub fn half_holds(seen: &[HalfSeen]) -> (bool, Value) {
    let once = vec![1; seen.len()];
    let own = |day: &HalfSeen| day.drawn;
    let mut found = Vec::with_capacity(REDRAWS);
    drawn(seen.len(), REDRAWS, SEED, |counts| {
        found.push(over(seen, counts, own));
    });
    let range = middle_90(found);
    let holds_1 = range.is_some_and(|[low, high]| low <= 1.0 && 1.0 <= high);
    let (many, days) = (seen.len() >= LEAST_DAYS, seen.len());
    let passes = holds_1 && many;
    let real_over = |drawn: &dyn Fn(&HalfSeen) -> f64| (days > 0).then(|| over(seen, &once, drawn));
    let used = [seen.first(), seen.last()].map(|day| day.map(|day| day.livelier));
    let report = json!({
        "days": days,
        "passes": passes,
        "word": (!many).then_some("few_days"),
        "real_over_drawn": real_over(&own),
        "in_90_of_100_redraws": range,
        "real_over_drawn_at_every_day_s_size": real_over(&|day| day.drawn / day.livelier),
        "size_used": used,
    });
    (passes, report)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/last_half_seen.rs"]
mod tests;
