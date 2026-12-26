use crate::whatif::bends_beside::beside_json;
use crate::whatif::bends_in_time::in_time_json;
use crate::whatif::day_parts::day_parts_json;
use crate::whatif::days::Day;
use crate::whatif::judge::{Missed, add_missed};
use crate::whatif::laid::{Block, Found, LaidDay, LaidOn, When, lost};
use crate::whatif::limits::Limits;
use crate::whatif::report::marked;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use time::Date;

const TOLD_OF_NIFTY: [&str; 2] = ["about", "looks"];
const WORDS_OF_JUDGEMENT: [&str; 8] = [
    "answer",
    "outcome",
    "passed",
    "all_passed",
    "judges",
    "lost",
    "a_tenth_less",
    "worse_at_most",
];
const ABOUT: &str = "the rule as NIFTY made it, laid on another index: every number of a day comes \
    from NIFTY's years before the day's own, in today's rule and in the new one alike; only the \
    clock is the index's own, from its index minutes, and the days left go by its own expiry. \
    judged: the days between the two dates of judged_between, and no other. Three conditions, all \
    of them asked: time alone, read by rule M as on NIFTY; single predictions; and no mark lost, \
    one of the three marks of the price rule that today's rule meets here and the new one does \
    not. A mark that both miss is told and decides nothing. shown: other days, and the days whose \
    expiry NIFTY has not; they decide nothing. Every index is read by itself, and nothing here is \
    added to NIFTY's";

pub type Dated = (Day, Option<Date>);

pub fn counts_json<'d>(days: impl Iterator<Item = &'d Dated>) -> Value {
    let days: Vec<&Dated> = days.collect();
    let left = |days: &[&Dated], left: usize| {
        let near = days.iter().filter(|(day, _)| day.days_left == left);
        near.count()
    };
    let mut years: BTreeMap<i32, Vec<&Dated>> = BTreeMap::new();
    for day in &days {
        years.entry(day.0.date.year()).or_default().push(day);
    }
    let years = years.into_iter().map(|(year, days)| {
        let count = json!({"expiry_days": left(&days, 0), "days_before": left(&days, 1)});
        (year.to_string(), count)
    });
    let weeks = days.iter().map(|(day, _)| {
        let (year, week, _) = day.date.to_iso_week_date();
        (year, week)
    });
    let nifty = |wanted: &dyn Fn(&Dated) -> bool| days.iter().filter(|day| wanted(day)).count();
    let date = |date: Option<Date>| json!(date.map(|date| date.to_string()));
    json!({
        "expiry_days": left(&days, 0),
        "days_before": left(&days, 1),
        "weeks": weeks.collect::<BTreeSet<_>>().len(),
        "first": date(days.iter().map(|(day, _)| day.date).min()),
        "last": date(days.iter().map(|(day, _)| day.date).max()),
        "years": years.collect::<Map<String, Value>>(),
        "nifty_has_their_expiry": nifty(&|(day, nifty)| *nifty == Some(day.expiry)),
        "with_an_expiry_of_their_own":
            nifty(&|(day, nifty)| nifty.is_some_and(|date| date != day.expiry)),
        "not_known_whether_nifty_has_it": nifty(&|(_, nifty)| nifty.is_none()),
    })
}

pub fn counted(on: LaidOn, days: &[Dated]) -> Value {
    let when = |wanted: When| {
        let days = days.iter();
        counts_json(days.filter(move |(day, _)| on.when(day.date) == wanted))
    };
    json!({
        "judged_between": span(on),
        "judging": when(When::Judging),
        "shown_before": when(When::Before),
        "shown_after": when(When::After),
    })
}

fn span(on: LaidOn) -> [String; 2] {
    on.judges_between().map(|date| date.to_string())
}

fn without(value: Value, names: &[&str]) -> Value {
    match value {
        Value::Object(held) => {
            let kept = held.into_iter();
            let kept = kept.filter(|(name, _)| !names.contains(&name.as_str()));
            let kept = kept.map(|(name, value)| (name, without(value, names)));
            Value::Object(kept.collect())
        }
        Value::Array(held) => {
            let kept = held.into_iter();
            Value::Array(kept.map(|value| without(value, names)).collect())
        }
        other => other,
    }
}

fn block_json(block: &Block, found: &Found, redraws: usize) -> Value {
    let mut missed = Missed::new();
    for day in &block.in_time {
        add_missed(&mut missed, &day.missed);
    }
    let single = beside_json(&block.beside, redraws);
    json!({
        "days": counts_json(block.days.iter()),
        "what_time_alone_takes": without(in_time_json(&found.in_time), &TOLD_OF_NIFTY),
        "single_predictions": without(single, &TOLD_OF_NIFTY),
        "marks_of_the_price_rule": {
            "today": marked(&found.today),
            "new": marked(&found.new),
            "lost": lost(&found.today, &found.new),
        },
        "expiry_day_further_out": day_parts_json(&block.parts),
        "missed_by_time_alone": missed,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct Told {
    pub report: Value,
    pub said: Value,
}

pub fn told(on: LaidOn, days: &[LaidDay], limits: &Limits, redraws: usize) -> Told {
    let when = |wanted: When| {
        let days = days.iter();
        days.filter(move |day| on.when(day.day.date) == wanted)
    };
    let judging = Block::of(when(When::Judging));
    let found = judging.read(limits, redraws);
    let shown = |block: Block| {
        let told = |block: &Block| block_json(block, &block.read(limits, redraws), redraws);
        let told = (!block.days.is_empty()).then(|| told(&block));
        json!(told.map(|told| without(told, &WORDS_OF_JUDGEMENT)))
    };
    let its_own = when(When::Judging).filter(|day| day.has_its_own_expiry());
    let conditions = found.conditions;
    let said = json!({
        "answer": on.says(conditions.answer()),
        "conditions": {
            "time_alone": conditions.time_alone.name(),
            "single_predictions": conditions.single_predictions.name(),
            "no_mark_lost": conditions.no_mark_lost.name(),
        },
        "marks_lost": lost(&found.today, &found.new),
    });
    let report = json!({
        "about": ABOUT,
        "what_it_can_say": on.can_say(),
        "judged_between": span(on),
        "answer": said["answer"],
        "conditions": said["conditions"],
        "judged": block_json(&judging, &found, redraws),
        "shown": {
            "before_it_judges": shown(Block::of(when(When::Before))),
            "after_it_judged": shown(Block::of(when(When::After))),
            "with_an_expiry_of_its_own": shown(Block::of(its_own)),
        },
    });
    Told { report, said }
}

pub fn laid_csv(on: LaidOn, days: &[LaidDay]) -> String {
    let mut text = String::from(
        "date,expiry,days_left,nifty_expires,in_the_judged_days,strikes,side,after,options,\
         missed_by_today_s_rule,missed_by_the_new_rule\n",
    );
    for held in days {
        let Day {
            date,
            expiry,
            days_left,
        } = held.day;
        let nifty = held.nifty_expires.map(|date| date.to_string());
        let nifty = nifty.unwrap_or_default();
        let judged = on.when(date) == When::Judging;
        for ((out, is_put, after), missing) in &held.beside.places {
            let side = if *is_put { "put" } else { "call" };
            let [today, new] = missing.rupees;
            let written = writeln!(
                text,
                "{date},{expiry},{days_left},{nifty},{judged},{},{side},{},{},{today:.6},{new:.6}",
                out.name(),
                after.name(),
                missing.options,
            );
            debug_assert!(written.is_ok());
        }
    }
    text
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/laid_report.rs"]
mod tests;
