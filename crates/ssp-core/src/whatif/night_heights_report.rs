use crate::metrics::stats::distribution::normal_quantile;
use crate::whatif::choice::CHOSEN_ON;
use crate::whatif::form::Way;
use crate::whatif::luck::Stands;
use crate::whatif::mark::{EVERY_TIME, FIVE_IN_100, Mark, Named, alike, ranges};
use crate::whatif::night_heights::{HEIGHT_FORMS, HeightSeen, MORNINGS};
use crate::whatif::nights_report::{marks_failed, mean, simplest};
use crate::whatif::nights_seen::{NightSeen, SEEDS};
use crate::whatif::paths::night_smiles::{FEW_NIGHTS, HeightForm};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use time::Date;

const BOTH_WAYS: &str = "falls_and_rises";
const WAYS: [&str; Way::ALL.len()] = ["falls", "rises"];
const JUDGES: usize = 0;
const RANK: &str = "mean rank";
const A_QUARTER: usize = 4;

#[derive(Clone, Copy)]
struct HeightDay<'a> {
    date: Date,
    days_left: usize,
    seen: &'a HeightSeen,
}

type Days<'a> = Vec<HeightDay<'a>>;

fn stands(day: &HeightDay<'_>, (form, seed): (usize, usize), at: usize) -> Option<Stands> {
    let stands = day.seen.seen[seed][form]?.stands[at];
    (stands.of > 0).then_some(stands)
}

fn rank(stands: &Stands) -> f64 {
    (stands.under as f64 + stands.alike as f64 / 2.0) / stands.of as f64
}

fn rank_by_luck(days: usize, level: f64) -> [f64; 2] {
    let at = normal_quantile((1.0 + level) / 2.0).unwrap_or(f64::INFINITY);
    let off = at / (12.0 * days as f64).sqrt();
    [0.5 - off, 0.5 + off]
}

fn of_a_way(minute: &str, group: &'static str, stands: &[Stands]) -> Vec<Mark> {
    let days = stands.len();
    let within = [("B1", FIVE_IN_100, 0.9), ("B2", A_QUARTER, 0.5)];
    let within = within.map(|(name, one_in, share)| {
        let held = stands.iter().filter(|stands| stands.is_within(one_in));
        let found = (days, held.count() as f64);
        let band = |level: f64| alike(days, share, level);
        Mark::by_luck((name, minute, group), found, EVERY_TIME, band)
    });
    let ranks = mean(stands.iter().map(rank)).unwrap_or(f64::NAN);
    let band = |level: f64| rank_by_luck(days, level);
    let rank = Mark::by_luck((RANK, minute, group), (days, ranks), EVERY_TIME, band);
    within.into_iter().chain([rank]).collect()
}

fn marks(days: &[HeightDay<'_>], of: (usize, usize)) -> Vec<Mark> {
    let mut marks = Vec::new();
    for (at, (minute, _)) in MORNINGS.iter().enumerate() {
        let every: Vec<Stands> = days.iter().filter_map(|day| stands(day, of, at)).collect();
        let named = Named {
            what: minute,
            group: BOTH_WAYS,
            all: true,
        };
        marks.extend(ranges(["B1", "B2"], named, &every));
        for (way, name) in Way::ALL.into_iter().zip(WAYS) {
            let its = days.iter().filter(|day| day.seen.ways[at] == way);
            let its: Vec<Stands> = its.filter_map(|day| stands(day, of, at)).collect();
            if !its.is_empty() {
                marks.extend(of_a_way(minute, name, &its));
            }
        }
    }
    marks
}

fn holds(marks: &[Mark]) -> bool {
    !marks.is_empty() && marks_failed(marks) == 0
}

fn missed(days: &[HeightDay<'_>], (form, seed): (usize, usize)) -> Option<f64> {
    let misses = days.iter().map(|day| Some(day.seen.seen[seed][form]?.miss));
    mean(misses.collect::<Option<Vec<f64>>>()?.into_iter())
}

fn chosen(days: &[HeightDay<'_>]) -> Option<usize> {
    let asked = |form: usize| holds(&marks(days, (form, JUDGES)));
    simplest(HEIGHT_FORMS, asked, |form, seed| missed(days, (form, seed)))
}

fn marks_told(days: &[HeightDay<'_>], form: usize) -> Value {
    let judged = marks(days, (form, JUDGES));
    let others = (1..SEEDS.len()).map(|seed| marks_failed(&marks(days, (form, seed))));
    json!({
        "days": days.len(),
        "failed": marks_failed(&judged),
        "failed_in_the_other_draws": others.collect::<Vec<usize>>(),
        "marks": judged.iter().map(Mark::json).collect::<Vec<Value>>(),
    })
}

fn misses_told(days: &[HeightDay<'_>]) -> Value {
    let forms = HeightForm::ALL.iter().enumerate().map(|(form, named)| {
        let draws = (0..SEEDS.len()).map(|seed| missed(days, (form, seed)));
        (named.name().to_string(), json!(draws.collect::<Vec<_>>()))
    });
    Value::Object(forms.collect())
}

fn answers_told(days: &[HeightDay<'_>]) -> Value {
    let mut years: BTreeMap<i32, Vec<[f64; Way::ALL.len()]>> = BTreeMap::new();
    for day in days {
        let answers = day.seen.answers;
        years.entry(day.date.year()).or_default().extend(answers);
    }
    let of = |answers: &[[f64; Way::ALL.len()]], way: usize| {
        let its = answers.iter().map(|answers| answers[way]);
        json!([
            its.clone().reduce(f64::min),
            mean(its.clone()),
            its.reduce(f64::max)
        ])
    };
    let years = years.iter().map(|(year, answers)| {
        let told = json!({
            "days": answers.len(),
            WAYS[0]: of(answers, 0),
            WAYS[1]: of(answers, 1),
        });
        (year.to_string(), told)
    });
    Value::Object(years.collect())
}

fn lenders_told(days: &[HeightDay<'_>], seen: &[NightSeen]) -> Value {
    let mut lenders: Vec<usize> = days.iter().map(|day| day.seen.lenders).collect();
    lenders.sort_unstable();
    let first = seen
        .iter()
        .filter(|day| CHOSEN_ON.contains(&day.date.year()));
    let few = |day: &&NightSeen| day.heights.as_ref().err() == Some(&FEW_NIGHTS);
    json!({
        "middle": lenders.get(lenders.len() / 2),
        "least": lenders.first(),
        "nights_of_2020_to_2022": first.clone().count(),
        "of_these_left_out_for_few": first.filter(few).count(),
    })
}

fn left_out(seen: &[NightSeen]) -> Value {
    let mut left_out: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for day in seen {
        if let Err(why) = day.heights {
            left_out.entry(why).or_default().push(day.date.to_string());
        }
    }
    json!(left_out)
}

pub fn night_heights_json(seen: &[NightSeen]) -> Value {
    let all = seen.iter().filter_map(|day| {
        Some(HeightDay {
            date: day.date,
            days_left: day.days_left,
            seen: day.heights.as_ref().ok()?,
        })
    });
    let all: Days<'_> = all.collect();
    let part = |is_in: &dyn Fn(&HeightDay<'_>) -> bool| -> Days<'_> {
        all.iter().copied().filter(|day| is_in(day)).collect()
    };
    let is_first = |day: &HeightDay<'_>| CHOSEN_ON.contains(&day.date.year());
    let first = part(&is_first);
    let later = part(&|day| !is_first(day));
    let of_an_expiry_day = part(&|day| day.days_left == 1);
    let form = chosen(&first);
    let tried = HeightForm::ALL.iter().enumerate().map(|(form, named)| {
        let told = json!({
            "comes_into_question": holds(&marks(&first, (form, JUDGES))),
            "chosen_on": marks_told(&first, form),
        });
        (named.name().to_string(), told)
    });
    let told = |days: &[HeightDay<'_>]| form.map(|form| marks_told(days, form));
    json!({
        "chosen": form.map(|form| HeightForm::ALL[form].name()),
        "tried_on_2020_to_2022": tried.collect::<Map<String, Value>>(),
        "chosen_on_all_days": told(&all),
        "chosen_on_the_later_years": told(&later),
        "mornings_of_an_expiry_day_judging_nothing": told(&of_an_expiry_day),
        "misses_on_2020_to_2022": misses_told(&first),
        "misses_on_all_days": misses_told(&all),
        "answers_of_the_night_least_mean_most": answers_told(&all),
        "past_nights_to_draw_from": lenders_told(&all, seen),
        "left_out": left_out(seen),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/night_heights_report.rs"]
mod tests;
