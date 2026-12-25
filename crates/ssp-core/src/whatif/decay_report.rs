use crate::whatif::decay::{Cells, DecayOfDay, NEAR, RULES};
use crate::whatif::judge::Missed;
use crate::whatif::verdicts::{WITHIN, rule_used, verdicts};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fmt::Write;

const ABOUT_STILL_HOURS: &str = "hours in which the index hardly moved, shown and not judged: \
    they are chosen by their outcome, and volatility tends to fall in them, so premiums lose more \
    than time took";

pub fn decay_json(days: &[DecayOfDay], redraws: usize) -> Value {
    let found = verdicts(days, redraws);
    let parts = found.iter().map(|part| {
        json!({
            "days_left": part.days_left,
            "part": part.part.name(),
            "strikes": part.strikes.name(),
            "rule": RULES[part.rule].0,
            "days": part.days,
            "options": part.options,
            "real_less_predicted_over_time": part.ratio,
            "range": part.range,
            "time_over_time_value": part.share,
            "outcome": part.outcome.name(),
            "same_contract_over_time": part.as_traded,
            "forward_moved": part.movement,
            "on_falls": part.on_falls,
            "on_rises": part.on_rises,
            "lean": part.lean,
        })
    });
    let parts: Vec<Value> = parts.collect();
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
        "rule_used": rule_used(&found),
        "parts": parts,
        "still_hours": still_hours(days),
        "about_still_hours": ABOUT_STILL_HOURS,
        "missed": missed(days),
    })
}

fn still_hours(days: &[DecayOfDay]) -> Vec<Value> {
    let mut held: BTreeMap<_, (usize, u32, f64, f64)> = BTreeMap::new();
    for day in days {
        for ((part, strikes), sums) in &day.still_hours {
            let row = held.entry((day.days_left, *part, *strikes)).or_default();
            row.0 += 1;
            row.1 += sums.options;
            row.2 += sums.lost;
            row.3 += sums.time[0];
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
        "date,days_left,part,strikes,options,time_value,premium_lost,forward_moved,lean,\
         real_less_m,time_by_m,same_contract_m,real_less_k,time_by_k,same_contract_k\n",
    );
    for day in days {
        let kinds: [(&str, &Cells); 2] = [("", &day.parts), ("still_hour_", &day.still_hours)];
        for (kind, cells) in kinds {
            for ((part, strikes), sums) in cells {
                let written = write!(
                    text,
                    "{},{},{kind}{},{},{},{:.4},{:.4},{:.6},{:.4}",
                    day.date,
                    day.days_left,
                    part.name(),
                    strikes.name(),
                    sums.options,
                    sums.time_value,
                    sums.lost,
                    sums.movement,
                    sums.lean,
                );
                debug_assert!(written.is_ok());
                for rule in 0..RULES.len() {
                    for value in [sums.errors[rule], sums.time[rule], sums.as_traded[rule]] {
                        let written = write!(text, ",{value:.4}");
                        debug_assert!(written.is_ok());
                    }
                }
                text.push('\n');
            }
        }
    }
    text
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/decay_report.rs"]
mod tests;
