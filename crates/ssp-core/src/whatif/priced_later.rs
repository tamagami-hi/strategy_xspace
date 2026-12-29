use crate::whatif::judging::Start;
use crate::whatif::known::NotKnown;
use crate::whatif::mark::Mark;
use crate::whatif::played::PlayedDay;
use crate::whatif::priced_seen::{
    ENDS, MOST_DAYS_LEFT, PRICED, PricedSeen, Ticks, marks_of, priced_on,
};
use serde_json::{Map, Value, json};

pub const LATER: &str = "2_or_more_days_left";
const LONGEST: usize = usize::MAX;
pub(super) const GROUPS: [(&str, [usize; 2]); 4] = [
    (LATER, [MOST_DAYS_LEFT + 1, LONGEST]),
    ("2_days_left", [2, 2]),
    ("3_days_left", [3, 3]),
    ("4_or_more_days_left", [4, LONGEST]),
];

pub fn priced_later<D: PlayedDay>(start: &Start<'_, D>) -> Option<Result<PricedSeen, NotKnown>> {
    let days_left = start.known.day().days_left;
    (days_left > MOST_DAYS_LEFT).then(|| priced_on(start, start.paths))
}

fn over_the_middle(days: &[&PricedSeen], of: usize, end: usize) -> Option<f64> {
    let over = days.iter().filter_map(|day| day.ticks[of][end]);
    let over: Vec<f64> = over.map(Ticks::rupees_over).collect();
    (!over.is_empty()).then(|| over.iter().sum::<f64>() / over.len() as f64)
}

pub fn priced_later_json(seen: &[PricedSeen]) -> Value {
    let mut groups = Map::new();
    for (name, [least, most]) in GROUPS {
        let is_its = |day: &&PricedSeen| (least..=most).contains(&day.days_left);
        let days: Vec<&PricedSeen> = seen.iter().filter(is_its).collect();
        let marks = marks_of((name, name == LATER), &days);
        let missed = marks.iter().filter(|mark| !mark.passes);
        let missed: Vec<String> = missed
            .map(|mark| format!("{} {}", mark.mark, mark.what))
            .collect();
        let mut over = Map::new();
        for (of, priced) in PRICED.iter().enumerate() {
            for (end, (at, _)) in ENDS.iter().enumerate() {
                let rupees = over_the_middle(&days, of, end);
                over.insert(format!("{priced} at {at}"), json!(rupees));
            }
        }
        let told = json!({
            "days": days.len(),
            "marks": marks.iter().map(Mark::json).collect::<Vec<Value>>(),
            "would_miss": missed,
            "rupees_over_the_middle": over,
        });
        groups.insert(name.to_string(), told);
    }
    json!({"judges": false, "groups": groups})
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/priced_later.rs"]
mod tests;
