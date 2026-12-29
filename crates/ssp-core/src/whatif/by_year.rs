use crate::whatif::luck::Stands;
use crate::whatif::mark::{FIVE_IN_100, SIDES};
use crate::whatif::seen::Seen;
use crate::whatif::ways::WHOLE;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

pub fn years_json(seen: &[Seen]) -> Value {
    let mut years: BTreeMap<i32, Vec<&Seen>> = BTreeMap::new();
    for day in seen {
        years.entry(day.date.year()).or_default().push(day);
    }
    let years = years.into_iter().map(|(year, days)| {
        let parts = WHOLE.iter().enumerate().map(|(of, part)| {
            let beyond = SIDES.map(|(side, is_outside): (&str, fn(Stands, usize) -> bool)| {
                let outside = days
                    .iter()
                    .filter(|day| is_outside(day.whole[of], FIVE_IN_100));
                (side.to_string(), json!(outside.count()))
            });
            let beyond = beyond.into_iter().collect::<Map<String, Value>>();
            (part.to_string(), Value::Object(beyond))
        });
        let mut told: Map<String, Value> = parts.collect();
        told.insert("days".to_string(), json!(days.len()));
        (year.to_string(), Value::Object(told))
    });
    Value::Object(years.collect())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/by_year.rs"]
mod tests;
