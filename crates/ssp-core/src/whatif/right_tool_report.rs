use crate::sweep::seeded::SplitMix64;
use crate::whatif::cooling::{CooledSeen, cooling_marks};
use crate::whatif::luck::Stands;
use crate::whatif::mark::{BY_LUCK, Mark, alike};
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
const THE_HOUR_AFTER: &str = "the_hour_after";
const HOUR_AFTER: &str = "hour_after";
const RATIOS: [&str; 3] = ["B5", "B8", HOUR_AFTER];
const A_YEAR: usize = 246;
const FIXED_WIDTHS: [(&str, f64); 4] = [("B1", 0.9), ("B2", 0.5), ("C1", 0.9), ("C2", 0.5)];

#[derive(Default)]
struct Told {
    trials: usize,
    hold: BTreeMap<&'static str, usize>,
    hold_index_and_prices: usize,
    hold_all: usize,
    lost: BTreeMap<String, usize>,
    not_asked: BTreeMap<String, usize>,
    against_their_limits: BTreeMap<String, [f64; 2]>,
}

fn named(mark: &Mark) -> String {
    format!("{} {}, {}", mark.mark, mark.what, mark.group)
}

pub fn against_its_limit(mark: &Mark) -> Option<f64> {
    let [low, high] = mark.band;
    let meant = match mark.mark {
        "B5" => high,
        _ => (low + high) / 2.0,
    };
    let against = mark.found / meant;
    (RATIOS.contains(&mark.mark) && against.is_finite()).then_some(against)
}

fn lost(marks: &[Mark]) -> Option<Vec<String>> {
    let lost = marks.iter().filter(|mark| !mark.passes).map(named);
    (!marks.is_empty()).then(|| lost.collect())
}

struct Lists {
    index: Vec<Mark>,
    prices: Vec<Mark>,
    cooling: Vec<Mark>,
    hour_after: Vec<Mark>,
}

pub fn wider_where_luck_asks(mark: Mark) -> Mark {
    let mut widths = FIXED_WIDTHS.iter();
    let Some((_, share)) = widths.find(|(name, _)| *name == mark.mark) else {
        return mark;
    };
    let [low, high] = alike(mark.days, *share, BY_LUCK);
    let band = [mark.band[0].min(low), mark.band[1].max(high)];
    let named = (mark.mark, mark.what.as_str(), mark.group);
    Mark::of(named, mark.days, (mark.found, band))
}

impl Lists {
    fn of(seen: &[Seen], (priced, cooled): (&[PricedSeen], &[CooledSeen])) -> Self {
        let judging = |mark: &Mark| mark.group == BOTH;
        let (hour_after, index) = marks(seen)
            .into_iter()
            .partition(|mark| mark.mark == HOUR_AFTER);
        Self {
            index,
            hour_after,
            prices: priced_marks(priced).into_iter().filter(judging).collect(),
            cooling: cooling_marks(cooled),
        }
    }

    fn wider(self) -> Self {
        let wider = |marks: Vec<Mark>| marks.into_iter().map(wider_where_luck_asks).collect();
        Self {
            index: wider(self.index),
            prices: wider(self.prices),
            ..self
        }
    }
}

impl Told {
    fn add(&mut self, lists: &Lists) {
        let index = gate(&lists.index);
        let missing = index.missing.into_iter();
        for name in missing.filter(|name| !name.ends_with(PINNED)) {
            *self.not_asked.entry(name).or_default() += 1;
        }
        let asked = lists.index.iter().filter(|mark| mark.word != Some("shown"));
        for mark in asked.chain(&lists.hour_after) {
            if let Some(against) = against_its_limit(mark) {
                let first = [f64::INFINITY, f64::NEG_INFINITY];
                let seen = self
                    .against_their_limits
                    .entry(named(mark))
                    .or_insert(first);
                *seen = [seen[0].min(against), seen[1].max(against)];
            }
        }
        let beside = lost(&lists.hour_after);
        let lists = [
            ("the_index", Some(index.failed)),
            ("the_prices", lost(&lists.prices)),
            (COOLING, lost(&lists.cooling)),
            (THE_HOUR_AFTER, beside),
        ];
        let (mut all, mut first_two) = (true, true);
        for (list, lost) in lists {
            let Some(lost) = lost else {
                continue;
            };
            all &= lost.is_empty() || list == THE_HOUR_AFTER;
            first_two &= lost.is_empty() || [COOLING, THE_HOUR_AFTER].contains(&list);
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
            "against_their_limits_least_and_most": self.against_their_limits,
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

#[derive(Clone, Copy)]
struct Asked {
    trials: usize,
    in_a_run: Option<usize>,
}

pub fn a_run<'a, T>(days: &'a [T], long: Option<usize>, dice: &mut SplitMix64) -> &'a [T] {
    let Some(long) = long.filter(|long| *long < days.len()) else {
        return days;
    };
    let from = dice.below((days.len() - long) as u64 + 1) as usize;
    &days[from..from + long]
}

fn add_both([stands, wider]: &mut [Told; 2], asked: Asked, lists: Lists) {
    stands.add(&lists);
    if asked.in_a_run.is_some() {
        wider.add(&lists.wider());
    }
}

fn right_tools(days: &[&RightToolSeen], in_a_row: Option<&[f64]>, asked: Asked) -> [Told; 2] {
    let (mut told, mut dice) = (<[Told; 2]>::default(), SplitMix64::new(SEED));
    let held = truths(days);
    for _ in 0..asked.trials {
        let run = a_run(days, asked.in_a_run, &mut dice);
        let places = in_a_row.map(|even| in_blocks(even, &mut dice));
        let each = run.iter().enumerate().map(|(at, day)| {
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
        add_both(&mut told, asked, Lists::of(&seen, (&more.0, &more.1)));
    }
    told
}

fn wrong_tools(days: &[&RightToolSeen], law: usize, asked: Asked) -> [Told; 2] {
    let (mut told, mut dice) = (<[Told; 2]>::default(), SplitMix64::new(SEED));
    let held = truths(days);
    for _ in 0..asked.trials {
        let run = a_run(days, asked.in_a_run, &mut dice);
        let mut place = || dice.below(held as u64) as usize;
        let seen = run.iter().map(|day| day.by_a_law[law][place()].clone());
        let seen: Vec<Seen> = seen.collect();
        add_both(&mut told, asked, Lists::of(&seen, (&[], &[])));
    }
    told
}

fn tools(days: &[&RightToolSeen], even: &[f64], asked: Asked) -> [Value; 2] {
    let by_itself = right_tools(days, None, asked);
    let in_a_row = right_tools(days, Some(even), asked);
    let wrong: Vec<[Told; 2]> = (0..LAWS.len())
        .map(|law| wrong_tools(days, law, asked))
        .collect();
    [0, 1].map(|rule| {
        let wrong = LAWS.iter().zip(&wrong);
        let wrong = wrong.map(|(law, told)| (law.name.to_string(), told[rule].json()));
        json!({
            "right_tools": {
                "each_day_by_itself": by_itself[rule].json(),
                "as_lively_in_a_row_as_the_real_days": in_a_row[rule].json(),
            },
            "wrong_tools": wrong.collect::<Map<String, Value>>(),
        })
    })
}

pub fn right_tool_json(seen: &[&RightToolSeen]) -> Value {
    told_by(seen, TRIALS, A_YEAR)
}

fn told_by(seen: &[&RightToolSeen], trials: usize, a_year: usize) -> Value {
    let mut days = seen.to_vec();
    days.sort_by_key(|day| day.date);
    let sizes: Vec<Stands> = days.iter().map(|day| day.real_size).collect();
    let even = even_places(&sizes);
    let trials = if truths(&days) == 0 { 0 } else { trials };
    let asked = |in_a_run: Option<usize>| tools(&days, &even, Asked { trials, in_a_run });
    let [whole, _] = asked(None);
    let in_a_year = (trials > 0 && days.len() >= a_year).then(|| {
        let [stands, wider] = asked(Some(a_year));
        json!({
            "days": a_year,
            "as_the_marks_stand": stands,
            "wider_where_luck_asks": wider,
        })
    });
    json!({
        "days": days.len(),
        "days_in_a_block": A_BLOCK,
        "right_tools": whole["right_tools"],
        "wrong_tools": whole["wrong_tools"],
        "in_a_year": in_a_year,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/right_tool_report.rs"]
mod tests;
