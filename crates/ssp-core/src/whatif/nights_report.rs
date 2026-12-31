use crate::whatif::choice::CHOSEN_ON;
use crate::whatif::judging::Answered;
use crate::whatif::mark::{Mark, Named, edges, ranges};
use crate::whatif::night_heights_report::night_heights_json;
use crate::whatif::nights_seen::{ENDS, FORMS, FormSeen, NightSeen, RIVALS, SEEDS};
use crate::whatif::parts::Parts;
use crate::whatif::past_day::NightKind;
use crate::whatif::paths::over_night::NightForm;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use time::Date;

const ALL: &str = "all_nights";
const JUDGES: usize = 0;
const CLOSE: usize = ENDS.len() - 1;
const THE_NIGHT: &str = "the night alone";

type Days<'a> = Vec<&'a NightSeen>;

fn marks(days: &[&NightSeen], (form, seed): (usize, usize)) -> Vec<Mark> {
    let of = |day: &NightSeen| -> FormSeen { day.seen[seed][form].clone() };
    let mut marks = Vec::new();
    for (end, (name, _)) in ENDS.iter().enumerate() {
        let stands: Vec<_> = days.iter().map(|day| of(day).ends[end]).collect();
        let named = Named {
            what: name,
            group: ALL,
            all: true,
        };
        marks.extend(ranges(["B1", "B2"], named, &stands));
        marks.extend(edges("B3", named, &stands));
    }
    for kind in NightKind::ALL {
        let nights = days.iter().filter(|day| day.kind == kind);
        let stands: Vec<_> = nights.map(|day| of(day).night).collect();
        let named = Named {
            what: THE_NIGHT,
            group: kind.name(),
            all: false,
        };
        marks.extend(ranges(["B1", "B2"], named, &stands));
    }
    marks
}

fn comes_into_question(marks: &[Mark]) -> bool {
    let asked = |mark: &&Mark| mark.mark == "B3" || mark.what == THE_NIGHT;
    !marks.is_empty() && marks.iter().filter(asked).all(|mark| mark.passes)
}

pub(super) fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0.0), |(sum, count), one| (sum + one, count + 1.0));
    (count > 0.0).then(|| sum / count)
}

fn missed(days: &[&NightSeen], (form, seed): (usize, usize), end: usize) -> Option<f64> {
    mean(days.iter().map(|day| day.seen[seed][form].misses[end]))
}

pub(super) fn simplest(
    forms: usize,
    comes_into_question: impl Fn(usize) -> bool,
    missed: impl Fn(usize, usize) -> Option<f64>,
) -> Option<usize> {
    let smaller = |form: usize, than: usize| {
        (0..SEEDS.len()).all(|seed| {
            let of = |form: usize| missed(form, seed);
            of(form)
                .zip(of(than))
                .is_some_and(|(form, than)| form < than)
        })
    };
    let into_question = (0..forms).filter(|form| comes_into_question(*form));
    into_question.reduce(|held, form| if smaller(form, held) { form } else { held })
}

pub(super) fn marks_failed(marks: &[Mark]) -> usize {
    marks.iter().filter(|mark| !mark.passes).count()
}

fn chosen(days: &[&NightSeen]) -> Option<usize> {
    let asked = |form: usize| comes_into_question(&marks(days, (form, JUDGES)));
    let missed = |form: usize, seed: usize| missed(days, (form, seed), CLOSE);
    simplest(FORMS, asked, missed)
}

fn of_years(seen: &[NightSeen], chosen_on: bool) -> Days<'_> {
    let is_in = |day: &&NightSeen| CHOSEN_ON.contains(&day.date.year()) == chosen_on;
    seen.iter().filter(is_in).collect()
}

fn marks_told(days: &[&NightSeen], form: usize) -> Value {
    let judged = marks(days, (form, JUDGES));
    let others = (1..SEEDS.len()).map(|seed| marks_failed(&marks(days, (form, seed))));
    json!({
        "days": days.len(),
        "failed": marks_failed(&judged),
        "failed_in_the_other_draws": others.collect::<Vec<usize>>(),
        "marks": judged.iter().map(Mark::json).collect::<Vec<Value>>(),
    })
}

fn misses_told(days: &[&NightSeen]) -> Value {
    let ends = ENDS.iter().enumerate().map(|(end, (name, _))| {
        let forms = NightForm::ALL.iter().enumerate().map(|(form, named)| {
            let draws = (0..SEEDS.len()).map(|seed| missed(days, (form, seed), end));
            (named.name().to_string(), json!(draws.collect::<Vec<_>>()))
        });
        let rivals = RIVALS.iter().enumerate().map(|(rival, name)| {
            let missed = mean(days.iter().map(|day| day.rivals[end][rival]));
            (name.to_string(), json!(missed))
        });
        let each: Map<String, Value> = forms.chain(rivals).collect();
        ((*name).to_string(), Value::Object(each))
    });
    Value::Object(ends.collect())
}

fn size(nights: &[&NightSeen], is_it: impl Fn(f64) -> bool) -> Value {
    let nights = nights.iter().filter(|night| is_it(night.real));
    let squares: Vec<f64> = nights.map(|night| night.real * night.real).collect();
    let count = squares.len();
    json!({"nights": count, "size": mean(squares.into_iter()).map(f64::sqrt)})
}

fn kinds_told(days: &[&NightSeen]) -> Value {
    let kinds = NightKind::ALL.iter().map(|kind| {
        let of: Days<'_> = days
            .iter()
            .filter(|day| day.kind == *kind)
            .copied()
            .collect();
        let most = of.iter().filter_map(|day| day.largest).reduce(f64::max);
        let beyond = |day: &&&NightSeen| day.largest.is_some_and(|most| day.real.abs() > most);
        let past = of.iter().map(|day| day.past_nights);
        let lent: Vec<&&NightSeen> = of.iter().filter(|day| day.lent_by != *kind).collect();
        let told = json!({
            "nights": of.len(),
            "past_nights": [past.clone().min(), past.max()],
            "lent_by_the_weekends": lent.len(),
            "largest_of_the_past_over_india_vix": most,
            "real_beyond_the_largest": of.iter().filter(beyond).count(),
            "falls": size(&of, |real| real < 0.0),
            "rises": size(&of, |real| real > 0.0),
        });
        (kind.name().to_string(), told)
    });
    Value::Object(kinds.collect())
}

fn vix_told(days: &[&NightSeen]) -> Value {
    let mut off: Vec<f64> = days.iter().filter_map(|day| day.vix_off).collect();
    let lean = mean(off.iter().copied());
    off.iter_mut().for_each(|off| *off = off.abs());
    off.sort_by(f64::total_cmp);
    let at = |share: usize| off.get(share * off.len() / 100).copied();
    json!({"days": off.len(), "lean": lean, "half_within": at(50), "90_of_100_within": at(90)})
}

pub fn nights_json(seen: &[NightSeen]) -> Value {
    let (first, later) = (of_years(seen, true), of_years(seen, false));
    let all: Days<'_> = seen.iter().collect();
    let form = chosen(&first);
    let tried = NightForm::ALL.iter().enumerate().map(|(form, named)| {
        let marks = marks(&first, (form, JUDGES));
        let told = json!({
            "comes_into_question": comes_into_question(&marks),
            "chosen_on": marks_told(&first, form),
        });
        (named.name().to_string(), told)
    });
    json!({
        "chosen": form.map(|form| NightForm::ALL[form].name()),
        "tried_on_2020_to_2022": tried.collect::<Map<String, Value>>(),
        "chosen_on_all_days": form.map(|form| marks_told(&all, form)),
        "chosen_on_the_later_years": form.map(|form| marks_told(&later, form)),
        "misses_on_2020_to_2022": misses_told(&first),
        "misses_on_all_days": misses_told(&all),
        "kinds_of_night": kinds_told(&all),
        "india_vix_kept_against_the_real_one_at_09_30": vix_told(&all),
        "height_at_the_money": night_heights_json(seen),
    })
}

pub fn nights_told(found: &[Answered<Parts>]) -> Value {
    let asked = |day: &Answered<Parts>| Some((day.date, day.found.as_ref().ok()?.night.clone()?));
    let nights: Vec<(Date, Result<NightSeen, &'static str>)> =
        found.iter().filter_map(asked).collect();
    let mut left_out: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (date, why) in nights
        .iter()
        .filter_map(|(date, night)| Some((date, night.as_ref().err()?)))
    {
        left_out.entry(why).or_default().push(date.to_string());
    }
    let seen: Vec<NightSeen> = nights
        .into_iter()
        .filter_map(|(_, night)| night.ok())
        .collect();
    let mut told = nights_json(&seen);
    told["left_out"] = json!(left_out);
    told
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/nights_report.rs"]
pub(crate) mod tests;
