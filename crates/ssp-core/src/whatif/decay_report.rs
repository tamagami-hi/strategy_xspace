use crate::whatif::alone::places;
use crate::whatif::decay::{
    Cells, DecayOfDay, NEAR, ON_THE_SAME, STILL_HOUR, WITH_DRIFT, WITH_THE_BEND,
};
use crate::whatif::judge::Missed;
use crate::whatif::span::{Pair, RULES};
use crate::whatif::times::Times;
use crate::whatif::verdicts::{Figure, REACHES_AT_MOST, Verdict, WITHIN, rule_used, verdicts};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fmt::Write;

const ABOUT_STILL_HOURS: &str = "hours in which the index hardly moved, shown and not judged: \
    they are chosen by their outcome, and volatility tends to fall in them, so premiums lose more \
    than time took";
const ABOUT_TWO_FIGURES: &str = "volatility answers a move, a fall more than a rise, and what it \
    gains on days that move it can give back on days that do not; so over_many_days adds the days \
    as they went, and back_where_it_was takes out what a fall, a rise and the square of their size \
    add, each per height moved: what is left when the index ends where it began, after its usual \
    ups and downs; neither says what happens if nothing moves at all";
const ABOUT_TWO_TRIES: &str = "two tries on the same days, named before either: the clock alone, \
    and what time does in the rule, its time dial and its drift, made from the years before; both \
    are judged against what the clock alone takes; a part takes the first that is trusted back \
    where it was, and is not shown where neither is, though it be trusted over many days";
const ABOUT_TRUSTED: &str = "trusted: the rupees that time takes are right within the limit; it \
    does not say that the clock is right, since one that is 10% off is not noticed; the last part \
    of an expiry day proves the averaging of the settlement and how the clock runs inside its half \
    hour, and nothing about the rest of the clock; failed: beyond the limit, and the range does \
    not hold nothing; not_known: everything else, also a part within the limit whose range reaches \
    past the limit on both sides, or past range_at_most on either";

pub fn decay_json(days: &[DecayOfDay], alone: &[Times], redraws: usize) -> Value {
    let found = verdicts(days, |day| &day.parts, redraws);
    let second = verdicts(days, |day| &day.with_drift, redraws);
    let rule = rule_used(&found);
    let near = NEAR.map(|left| {
        let held = days.iter().filter(|day| day.days_left == left);
        (left.to_string(), json!(held.count()))
    });
    json!({
        "days": near.into_iter().collect::<Map<String, Value>>(),
        "first": days.iter().map(|day| day.date).min().map(|date| date.to_string()),
        "last": days.iter().map(|day| day.date).max().map(|date| date.to_string()),
        "redraws": redraws,
        "limit": WITHIN,
        "range_at_most": REACHES_AT_MOST,
        "rule_used": RULES[rule],
        "about_trusted": ABOUT_TRUSTED,
        "about_two_figures": ABOUT_TWO_FIGURES,
        "parts": rows(&found),
        "parts_with_drift": rows(&second),
        "about_two_tries": ABOUT_TWO_TRIES,
        "taken": taken(&found, &second, rule),
        "time_and_drift": time_and_drift(alone),
        "still_hours": still_hours(days),
        "about_still_hours": ABOUT_STILL_HOURS,
        "missed": missed(days),
    })
}

fn taken(first: &[Verdict], second: &[Verdict], rule: usize) -> Vec<Value> {
    let held = first.iter().zip(second);
    let held = held.filter(|(part, _)| part.rule == rule);
    held.map(|(part, with_drift)| {
        let tried = [
            (part.back_where_it_was, "clock"),
            (with_drift.back_where_it_was, "clock_and_drift"),
        ];
        let taken = tried.iter().find(|(figure, _)| figure.is_trusted());
        json!({
            "days_left": part.days_left,
            "part": part.part.name(),
            "strikes": part.strikes.name(),
            "by": taken.map(|(_, by)| by),
        })
    })
    .collect()
}

fn time_and_drift(years: &[Times]) -> Vec<Value> {
    let every = years
        .iter()
        .flat_map(|times| places().map(move |at| (times, at)));
    let made = every.filter_map(|(times, (after, group))| {
        let made = times.at(after, group)?;
        Some(json!({
            "year": times.year,
            "after": after.name(),
            "group": group.name(),
            "time": made.alone().time,
            "time_range": made.time_range,
            "time_inside": made.time_inside,
            "drift": made.alone().drift,
            "drift_range": made.drift_range,
            "drift_inside": made.drift_inside,
            "drift_points_an_hour": made.points_an_hour,
            "days": made.days,
        }))
    });
    made.collect()
}

pub(super) fn figure(of: &Figure) -> Value {
    json!({
        "real_less_predicted_over_time": of.off_by,
        "range": of.range,
        "outcome": of.outcome.name(),
    })
}

fn rows(found: &[Verdict]) -> Vec<Value> {
    let parts = found.iter().map(|part| {
        json!({
            "days_left": part.days_left,
            "part": part.part.name(),
            "proves": part.part.proves(),
            "strikes": part.strikes.name(),
            "rule": RULES[part.rule],
            "days": part.days,
            "options": part.options,
            "over_many_days": figure(&part.over_many_days),
            "back_where_it_was": figure(&part.back_where_it_was),
            "a_fall_adds": part.a_fall_adds,
            "a_rise_adds": part.a_rise_adds,
            "time_over_time_value": part.share,
            "options_traded_at_both": part.traded,
            "same_contract_over_time": part.as_traded,
            "forward_moved": part.movement,
            "on_falls": part.on_falls,
            "on_rises": part.on_rises,
            "lean": part.lean,
        })
    });
    parts.collect()
}

fn still_hours(days: &[DecayOfDay]) -> Vec<Value> {
    let mut held: BTreeMap<_, (usize, u32, f64, f64)> = BTreeMap::new();
    for day in days {
        for ((part, strikes), sums) in &day.still_hours {
            let row = held.entry((day.days_left, *part, *strikes)).or_default();
            row.0 += 1;
            row.1 += sums.traded.options;
            row.2 += sums.traded.lost;
            row.3 += sums.traded.clock[0];
        }
    }
    let rows = held.into_iter();
    rows.map(
        |((days_left, part, strikes), (hours, options, lost, time))| {
            json!({
                "days_left": days_left,
                "part": part.name(),
                "strikes": strikes.name(),
                "hours": hours,
                "options": options,
                "premium_lost": lost,
                "time_by_m": time,
            })
        },
    )
    .collect()
}

fn missed(days: &[DecayOfDay]) -> Missed {
    let mut all = Missed::new();
    for (reason, count) in days.iter().flat_map(|day| &day.missed) {
        *all.entry(reason.clone()).or_default() += count;
    }
    all
}

pub fn decay_csv(days: &[DecayOfDay]) -> String {
    let mut text = String::from(
        "date,days_left,part,strikes,options,time_value,forward_moved,heights_moved,lean,\
         real_less_m,time_by_m,clock_by_m,real_less_k,time_by_k,clock_by_k,\
         traded_at_both,premium_lost,same_contract_m,their_clock_m,same_contract_k,their_clock_k\n",
    );
    for day in days {
        let kinds: [(&str, &Cells); 5] = [
            ("", &day.parts),
            (WITH_DRIFT, &day.with_drift),
            (STILL_HOUR, &day.still_hours),
            (ON_THE_SAME, &day.on_the_same),
            (WITH_THE_BEND, &day.bent),
        ];
        for (kind, cells) in kinds {
            for ((part, strikes), sums) in cells {
                let written = write!(
                    text,
                    "{},{},{kind}{},{},{},{:.4},{:.6},{:.4},{:.4}",
                    day.date,
                    day.days_left,
                    part.name(),
                    strikes.name(),
                    sums.options,
                    sums.time_value,
                    sums.movement,
                    sums.heights,
                    sums.lean,
                );
                debug_assert!(written.is_ok());
                let traded = &sums.traded;
                add(&mut text, [sums.errors, sums.time, sums.clock]);
                let written = write!(text, ",{},{:.4}", traded.options, traded.lost);
                debug_assert!(written.is_ok());
                add(&mut text, [traded.errors, traded.clock]);
                text.push('\n');
            }
        }
    }
    text
}

fn add<const COUNT: usize>(text: &mut String, values: [Pair<f64>; COUNT]) {
    for rule in 0..RULES.len() {
        for value in values {
            let written = write!(text, ",{:.4}", value[rule]);
            debug_assert!(written.is_ok());
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/decay_report.rs"]
mod tests;
