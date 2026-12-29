use crate::whatif::choice::CHOSEN_ON;
use crate::whatif::form::Way;
use crate::whatif::luck::Stands;
use crate::whatif::mark::EDGE;
use crate::whatif::ranges::LEFT;
use crate::whatif::redraw::share_above_zero;
use crate::whatif::shock_timing::{AfterAShock, Cooled, JOINS, TIMINGS, TimingSeen};
use serde_json::{Map, Value, json};

const WAYS: [&str; Way::ALL.len()] = ["after_a_fall", "after_a_rise"];
const REDRAWS: usize = 2_000;
const SEED: u64 = 0x5D0C_7133;
const UNLIKE: f64 = 0.975;
const OF_A_SIZE: f64 = 0.25;
const LEAST_PATHS: f64 = 30.0;
const A_HALF: usize = 4;

fn cooled_told(cooled: Cooled) -> Value {
    json!({"paths": cooled.paths, "mean": cooled.mean(), "spread": cooled.spread()})
}

fn summed(days: &[&AfterAShock], of: impl Fn(&AfterAShock) -> Cooled) -> Cooled {
    let none = Cooled::default();
    days.iter().map(|day| of(day)).fold(none, Cooled::with)
}

fn by_timing(days: &[&AfterAShock]) -> Value {
    let timings = TIMINGS.iter().enumerate().map(|(timing, name)| {
        let joins = JOINS.iter().enumerate().map(|(join, name)| {
            let cooled = summed(days, |day| day.cooled[timing][join]);
            ((*name).to_string(), cooled_told(cooled))
        });
        let joins = joins.collect::<Map<String, Value>>();
        ((*name).to_string(), Value::Object(joins))
    });
    Value::Object(timings.collect())
}

fn difference(day: &AfterAShock) -> Option<f64> {
    let [same, other] = day
        .cooled
        .map(|joins| joins.into_iter().fold(Cooled::default(), Cooled::with));
    let enough = same.paths >= LEAST_PATHS && other.paths >= LEAST_PATHS;
    enough.then(|| Some(other.mean()? - same.mean()?))?
}

fn spread(day: &AfterAShock) -> Option<f64> {
    let every = day.cooled.into_iter().flatten();
    every.fold(Cooled::default(), Cooled::with).spread()
}

fn real_told(days: &[&AfterAShock], timing: usize) -> Value {
    let stands = days.iter().filter_map(|day| day.real?[timing]);
    let stands: Vec<Stands> = stands.collect();
    let count = |holds: &dyn Fn(&Stands) -> bool| stands.iter().filter(|day| holds(day)).count();
    json!({
        "days": stands.len(),
        "below": count(&|day| day.is_below(EDGE)),
        "above": count(&|day| day.is_above(EDGE)),
        "within_the_half": count(&|day| day.is_within(A_HALF)),
    })
}

fn way_told(seen: &[&TimingSeen], way: usize) -> (Value, bool) {
    let of = |left: Option<usize>| -> Vec<&AfterAShock> {
        let is_in = |day: &&&TimingSeen| left.is_none_or(|left| day.days_left.min(2) == left);
        seen.iter()
            .filter(is_in)
            .map(|day| &day.ways[way])
            .collect()
    };
    let days = of(None);
    let gains: Vec<f64> = days.iter().filter_map(|day| difference(day)).collect();
    let share = share_above_zero(&gains, REDRAWS, SEED);
    let one_sided = share.is_some_and(|share| share >= UNLIKE || share <= 1.0 - UNLIKE);
    let mean = (!gains.is_empty()).then(|| gains.iter().sum::<f64>() / gains.len() as f64);
    let spreads: Vec<f64> = days.iter().filter_map(|day| spread(day)).collect();
    let usual = spreads.iter().sum::<f64>() / spreads.len() as f64;
    let unlike = one_sided && mean.is_some_and(|mean| mean.abs() >= OF_A_SIZE * usual);
    let left = LEFT.iter().enumerate();
    let left = left.map(|(left, name)| ((*name).to_string(), by_timing(&of(Some(left)))));
    let real = TIMINGS.iter().enumerate();
    let real = real.map(|(timing, name)| ((*name).to_string(), real_told(&days, timing)));
    let told = json!({
        "all_days": by_timing(&days),
        "by_days_left": left.collect::<Map<String, Value>>(),
        "one_day_lent_both": cooled_told(summed(&days, |day| day.of_one_day)),
        "real_days_among_them": real.collect::<Map<String, Value>>(),
        "other_half_less_same_half": {
            "days_with_enough_paths_on_both_sides": gains.len(),
            "mean": mean,
            "spread_of_the_paths_on_a_day": usual,
            "above_nothing_in_so_many_redraws": share,
        },
        "they_cool_unlike": unlike,
    });
    (told, unlike)
}

pub fn timing_json(seen: &[TimingSeen]) -> Value {
    let days = seen.iter();
    let days = days.filter(|day| CHOSEN_ON.contains(&day.date.year()));
    let days: Vec<&TimingSeen> = days.collect();
    let ways = [0, 1].map(|way| way_told(&days, way));
    let dropped = ways.iter().all(|(_, unlike)| !unlike);
    let ways = WAYS.iter().zip(ways);
    let ways = ways.map(|(name, (told, _))| ((*name).to_string(), told));
    json!({
        "judges": false,
        "years": [CHOSEN_ON.start(), CHOSEN_ON.end()],
        "days": days.len(),
        "ways": ways.collect::<Map<String, Value>>(),
        "the_idea_is_dropped": (!days.is_empty()).then_some(dropped),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/shock_timing_report.rs"]
mod tests;
