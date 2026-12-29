use crate::sweep::seeded::SplitMix64;
use crate::whatif::cooling::{CooledSeen, cooling_marks};
use crate::whatif::luck::Stands;
use crate::whatif::mark::Mark;
use crate::whatif::pin::PINNED;
use crate::whatif::priced_seen::{BOTH, PricedSeen, priced_marks};
use crate::whatif::ranges::{gate, marks};
use crate::whatif::right_tool::{LAWS, RightToolSeen, Truth};
use crate::whatif::seen::Seen;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

const SEED: u64 = 0x7E57_0F7E_5754;
const A_BLOCK: usize = 20;
const TRIALS: usize = 1_000;
const COOLING: &str = "the_cooling";

#[derive(Default)]
struct Told {
    trials: usize,
    hold: BTreeMap<&'static str, usize>,
    hold_index_and_prices: usize,
    hold_all: usize,
    lost: BTreeMap<String, usize>,
    not_asked: BTreeMap<String, usize>,
}

fn lost(marks: &[Mark], judges: impl Fn(&Mark) -> bool) -> Option<Vec<String>> {
    let lost = marks.iter().filter(|mark| judges(mark) && !mark.passes);
    let lost = lost.map(|mark| format!("{} {}, {}", mark.mark, mark.what, mark.group));
    (!marks.is_empty()).then(|| lost.collect())
}

impl Told {
    fn add(&mut self, seen: &[Seen], (priced, cooled): (&[PricedSeen], &[CooledSeen])) {
        let index = gate(&marks(seen));
        let missing = index.missing.into_iter();
        for name in missing.filter(|name| !name.ends_with(PINNED)) {
            *self.not_asked.entry(name).or_default() += 1;
        }
        let prices = lost(&priced_marks(priced), |mark| mark.group == BOTH);
        let cooling = lost(&cooling_marks(cooled), |_| true);
        let lists = [
            ("the_index", Some(index.failed)),
            ("the_prices", prices),
            (COOLING, cooling),
        ];
        let (mut all, mut first_two) = (true, true);
        for (list, lost) in lists {
            let Some(lost) = lost else {
                continue;
            };
            all &= lost.is_empty();
            first_two &= lost.is_empty() || list == COOLING;
            *self.hold.entry(list).or_default() += usize::from(lost.is_empty());
            for name in lost {
                *self.lost.entry(name).or_default() += 1;
            }
        }
        self.trials += 1;
        self.hold_all += usize::from(all);
        self.hold_index_and_prices += usize::from(first_two);
    }

    fn json(&self) -> Value {
        json!({
            "trials": self.trials,
            "hold_the_index_s_and_the_prices": self.hold_index_and_prices,
            "hold_every_list": self.hold_all,
            "hold": self.hold,
            "lost": self.lost,
            "not_asked": self.not_asked,
        })
    }
}

pub fn even_places(sizes: &[Stands]) -> Vec<f64> {
    let share = |at: usize| {
        let stands = &sizes[at];
        (stands.under as f64 + stands.alike as f64 / 2.0) / stands.of.max(1) as f64
    };
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by(|a, b| share(*a).total_cmp(&share(*b)));
    let mut even = vec![0.0; sizes.len()];
    for (rank, at) in order.into_iter().enumerate() {
        even[at] = (rank as f64 + 0.5) / sizes.len() as f64;
    }
    even
}

pub fn in_blocks(even: &[f64], dice: &mut SplitMix64) -> Vec<f64> {
    let days = even.len();
    let mut drawn = Vec::with_capacity(days + A_BLOCK);
    while drawn.len() < days {
        let from = dice.below(days as u64) as usize;
        drawn.extend((0..A_BLOCK).map(|day| even[(from + day) % days]));
    }
    drawn.truncate(days);
    drawn
}

fn truths(days: &[&RightToolSeen]) -> usize {
    let truths = days.iter().map(|day| day.by_its_own.len());
    truths.min().unwrap_or_default()
}

fn right_tools(days: &[&RightToolSeen], in_a_row: Option<&[f64]>, trials: usize) -> Told {
    let (mut told, mut dice) = (Told::default(), SplitMix64::new(SEED));
    let held = truths(days);
    for _ in 0..trials {
        let places = in_a_row.map(|even| in_blocks(even, &mut dice));
        let each = days.iter().enumerate().map(|(at, day)| {
            let place = match &places {
                Some(places) => (places[at] * held as f64) as usize,
                None => dice.below(held as u64) as usize,
            };
            &day.by_its_own[place.min(held - 1)]
        });
        let truths: Vec<&Truth> = each.collect();
        let seen: Vec<Seen> = truths.iter().map(|truth| truth.seen.clone()).collect();
        let priced = truths.iter().filter_map(|truth| truth.priced.clone());
        let cooled = truths.iter().filter_map(|truth| truth.cooled.clone());
        let more: (Vec<PricedSeen>, Vec<CooledSeen>) = (priced.collect(), cooled.collect());
        told.add(&seen, (&more.0, &more.1));
    }
    told
}

fn wrong_tools(days: &[&RightToolSeen], law: usize, trials: usize) -> Told {
    let (mut told, mut dice) = (Told::default(), SplitMix64::new(SEED));
    let held = truths(days);
    for _ in 0..trials {
        let mut place = || dice.below(held as u64) as usize;
        let seen = days.iter().map(|day| day.by_a_law[law][place()].clone());
        told.add(&seen.collect::<Vec<Seen>>(), (&[], &[]));
    }
    told
}

pub fn right_tool_json(seen: &[&RightToolSeen]) -> Value {
    told_by(seen, TRIALS)
}

fn told_by(seen: &[&RightToolSeen], trials: usize) -> Value {
    let mut days = seen.to_vec();
    days.sort_by_key(|day| day.date);
    let sizes: Vec<Stands> = days.iter().map(|day| day.real_size).collect();
    let even = even_places(&sizes);
    let trials = if truths(&days) == 0 { 0 } else { trials };
    let wrong = LAWS.iter().enumerate().map(|(law, of)| {
        let told = wrong_tools(&days, law, trials).json();
        (of.name.to_string(), told)
    });
    json!({
        "days": days.len(),
        "days_in_a_block": A_BLOCK,
        "right_tools": {
            "each_day_by_itself": right_tools(&days, None, trials).json(),
            "as_lively_in_a_row_as_the_real_days": right_tools(&days, Some(&even), trials).json(),
        },
        "wrong_tools": wrong.collect::<Map<String, Value>>(),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/right_tool_report.rs"]
mod tests;
