use crate::whatif::fades::Small;
use crate::whatif::own_part::AtAnEnd;
use crate::whatif::own_part_pieces::SMALL_MOVES;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OfAYear {
    pub weight: f64,
    pub ratio: f64,
    pub by_its_own_clock: f64,
    pub ruled: f64,
    pub by_its_own_rule: f64,
    pub by_both: f64,
    pub small: Small,
}

pub fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0.0), |(sum, count), value| (sum + value, count + 1.0));
    (count > 0.0).then(|| sum / count)
}

pub fn share_with_a_rule(years: &BTreeMap<i32, OfAYear>) -> f64 {
    let sum = |of: fn(&OfAYear) -> f64| years.values().map(of).sum::<f64>();
    sum(|held| held.ruled) / sum(|held| held.weight)
}

pub fn lenders_told(ends: &[&AtAnEnd]) -> Value {
    let years: BTreeSet<i32> = ends
        .iter()
        .flat_map(|end| end.years.keys())
        .copied()
        .collect();
    let each = years.into_iter().map(|year| {
        let held: Vec<&OfAYear> = ends.iter().filter_map(|end| end.years.get(&year)).collect();
        let of = |sum: fn(&OfAYear) -> f64| mean(held.iter().map(|held| sum(held) / held.weight));
        let share = ends.iter().map(|end| {
            let whole: f64 = end.years.values().map(|held| held.weight).sum();
            end.years.get(&year).map_or(0.0, |held| held.weight) / whole
        });
        let ruled = |sum: fn(&OfAYear) -> f64| {
            let held = held.iter().filter(|held| held.ruled > 0.0);
            mean(held.map(|held| sum(held) / held.ruled))
        };
        let told = json!({
            "share_of_the_weight": mean(share.filter(|share| share.is_finite())),
            "ratio": of(|held| held.ratio),
            "by_the_clock_of_its_own_day": of(|held| held.by_its_own_clock),
            "by_the_rule_of_its_own_year": ruled(|held| held.by_its_own_rule),
            "by_both_of_its_own_time": ruled(|held| held.by_both),
            "how_far_its_small_moves_go": SMALL_MOVES.iter().enumerate().map(|(of, name)| {
                let far = held.iter().map(|held| held.small[of] / held.weight);
                ((*name).to_string(), json!(mean(far.filter(|far| far.is_finite()))))
            }).collect::<Map<String, Value>>(),
        });
        (year.to_string(), told)
    });
    Value::Object(each.collect())
}
