use crate::whatif::ranked::{FIRST, Form};
use crate::whatif::redraw::{SEED, share_above_zero};
use crate::whatif::ten::{LATER, SCORES, TenSeen, Worth};
use serde_json::{Map, Value, json};

pub const JUDGED_AT: usize = 150;
const CHOSEN_UNTIL: i32 = 2022;
const ALIKE: f64 = 0.005;
const LESS_BY: f64 = 0.02;
const REDRAWS: usize = 10_000;
const NEEDED: f64 = 0.95;

fn mean(days: &[&TenSeen], of: impl Fn(&TenSeen) -> f64) -> f64 {
    days.iter().map(|day| of(day)).sum::<f64>() / days.len() as f64
}

pub fn simplest(misses: [f64; Form::ALL.len()]) -> usize {
    let least = misses.iter().copied().fold(f64::INFINITY, f64::min);
    let alike = misses
        .iter()
        .position(|miss| *miss <= least * (1.0 + ALIKE));
    alike.unwrap_or_default()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Beside {
    pub less_by: f64,
    pub share_of_redraws: Option<f64>,
    pub passes: bool,
}

fn beside(days: &[&TenSeen], form: usize, rival: impl Fn(&TenSeen) -> f64) -> Beside {
    let gains: Vec<f64> = days
        .iter()
        .map(|day| (1.0 - LESS_BY) * rival(day) - day.first[form])
        .collect();
    let share = share_above_zero(&gains, REDRAWS, SEED);
    Beside {
        less_by: 1.0 - mean(days, |day| day.first[form]) / mean(days, &rival),
        share_of_redraws: share,
        passes: share.is_some_and(|share| share >= NEEDED),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Contest {
    pub form: Form,
    pub chosen_on: usize,
    pub misses: [f64; Form::ALL.len()],
    pub judged_on: usize,
    pub nearest: Beside,
    pub by_chance: Beside,
}

impl Contest {
    pub fn passes(&self) -> bool {
        self.nearest.passes && self.by_chance.passes
    }
}

pub fn contest(seen: &[TenSeen]) -> Option<Contest> {
    let at = seen.iter().filter(|day| day.read_at == JUDGED_AT);
    let (choose, judge): (Vec<&TenSeen>, Vec<&TenSeen>) =
        at.partition(|day| day.date.year() <= CHOSEN_UNTIL);
    if choose.is_empty() || judge.is_empty() {
        return None;
    }
    let misses = std::array::from_fn(|form| mean(&choose, |day| day.first[form]));
    let form = simplest(misses);
    Some(Contest {
        form: Form::ALL[form],
        chosen_on: choose.len(),
        misses,
        judged_on: judge.len(),
        nearest: beside(&judge, form, |day| day.nearest),
        by_chance: beside(&judge, form, |day| day.by_chance),
    })
}

fn by_form(of: impl Fn(usize) -> f64) -> Value {
    let each = Form::ALL.iter().enumerate();
    let each = each.map(|(at, form)| (form.name().to_string(), json!(of(at))));
    Value::Object(each.collect::<Map<String, Value>>())
}

fn table(days: &[&TenSeen]) -> Value {
    json!({
        "days": days.len(),
        "the_ten": by_form(|form| mean(days, |day| day.first[form])),
        "the_ten_as_drawn_from_the_present_price": by_form(|form| mean(days, |day| day.first_as_drawn[form])),
        "the_ten_as_they_stand": by_form(|form| mean(days, |day| day.as_they_stand[form])),
        "nearest_now": mean(days, |day| day.nearest),
        "nearest_now_as_drawn_from_the_present_price": mean(days, |day| day.nearest_as_drawn),
        "by_chance_from_the_fresh_picture": mean(days, |day| day.by_chance),
        "all_weighed_by_score": by_form(|form| mean(days, |day| day.weighed[form])),
    })
}

fn worth(days: &[&TenSeen], form: usize) -> Vec<Value> {
    let of_score = |at: usize| {
        let mut sum = Worth::default();
        for day in days {
            let one = &day.worth[form][at];
            sum.paths += one.paths;
            for (sum, one) in sum.away.iter_mut().zip(one.away) {
                (sum.0, sum.1) = (sum.0 + one.0, sum.1 + one.1);
            }
        }
        let from = if at == 0 { 1 } else { SCORES[at - 1] };
        let to = SCORES.get(at).map_or(100, |next| next - 1);
        let away = LATER.iter().zip(sum.away).map(|(later, (sum, count))| {
            json!({
                "minutes_later": later,
                "away_in_usual_moves": (count > 0).then(|| sum / count as f64),
            })
        });
        json!({
            "score": [from, to],
            "paths": sum.paths,
            "from_the_index": away.collect::<Vec<Value>>(),
        })
    };
    (0..=SCORES.len()).map(of_score).collect()
}

fn clock(minute: usize) -> String {
    let minute = 9 * 60 + 15 + minute;
    format!("{:02}:{:02}", minute / 60, minute % 60)
}

pub fn ten_json(seen: &[TenSeen]) -> Value {
    let found = contest(seen);
    let mut readings: Vec<usize> = seen.iter().map(|day| day.read_at).collect();
    readings.sort_unstable();
    readings.dedup();
    let at = |reading: usize| -> Vec<&TenSeen> {
        seen.iter().filter(|day| day.read_at == reading).collect()
    };
    let shown = readings.iter().map(|reading| {
        let days = at(*reading);
        let group = |name: String, holds: &dyn Fn(&TenSeen) -> bool| {
            let days: Vec<&TenSeen> = days.iter().copied().filter(|day| holds(day)).collect();
            (!days.is_empty()).then(|| (name, table(&days)))
        };
        let thirds = crate::whatif::ranges::THIRDS.iter().enumerate();
        let thirds =
            thirds.filter_map(|(at, name)| group(name.to_string(), &|day| day.third == Some(at)));
        let left = ["expiry_day", "1_day_left", "2_or_more_left"]
            .iter()
            .enumerate();
        let left = left
            .filter_map(|(at, name)| group(name.to_string(), &|day| day.days_left.min(2) == at));
        let groups: Map<String, Value> = thirds.chain(left).collect();
        let form = found.as_ref().map_or(0, |found| {
            let of = Form::ALL.iter().position(|form| *form == found.form);
            of.unwrap_or_default()
        });
        json!({
            "read_at": clock(*reading),
            "judges": *reading == JUDGED_AT,
            "all_days": table(&days),
            "groups": groups,
            "what_a_score_was_worth": worth(&days, form),
        })
    });
    let shown: Vec<Value> = shown.collect();
    let beside = |beside: &Beside| {
        json!({
            "less_by": beside.less_by,
            "asked": LESS_BY,
            "share_of_redraws": beside.share_of_redraws,
            "passes": beside.passes,
        })
    };
    json!({
        "paths_named": FIRST,
        "kept_from": clock(crate::whatif::judging::DECIDES),
        "judged": found.as_ref().map(|found| json!({
            "form": found.form.name(),
            "chosen_on": {"until": CHOSEN_UNTIL, "days": found.chosen_on,
                "misses": by_form(|form| found.misses[form])},
            "days": found.judged_on,
            "beside_the_nearest_now": beside(&found.nearest),
            "beside_ten_by_chance": beside(&found.by_chance),
            "passes": found.passes(),
            "word": if found.passes() { "likely" } else { "closest_so_far" },
        })),
        "readings": shown,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/ten_marks.rs"]
mod tests;
