use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{
    DRIFT_APART, FINER, Least, MARKS, add, begin, head, held, read_with, unwritten,
};
use crate::check_whatif_exam::{chosen, judged_rule};
use crate::cli_whatif::LaterArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::bends_read::NO_BENDS;
use ssp_core::whatif::days::{FreeDay, Index};
use ssp_core::whatif::form::Form;
use ssp_core::whatif::later::{Bending, Later, LaterDay, Numbers, bending, later_day};
use ssp_core::whatif::later_report::{Found, later_json};
use ssp_core::whatif::later_usual::{Line, bends_of_a_line, lines};
use ssp_core::whatif::limits::Limits;
use ssp_core::whatif::make::{Ruled, YearRule};
use ssp_core::whatif::measure::{LeftOut, NO_RULE, Setting, made_from};
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::threads::spread;
use ssp_core::whatif::versions::DialsOf;
use std::collections::BTreeMap;

pub(super) type Made = BTreeMap<Later, Vec<YearRule>>;

pub(super) fn of_the_year(
    made: &Made,
    (form, group, year): (Form, Later, i32),
) -> Option<Ruled<'_>> {
    let rule = made[&group].iter().find(|rule| rule.year == year)?;
    Some(Ruled { form, rule })
}

pub(crate) fn later(args: &LaterArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let chosen = chosen(&args.rule)?;
    let folder = begin(folders, None)?;
    let held = held(folders, &rows, Index::Nifty, least)?;
    let listing = held.free_days();
    let form = chosen.rule.form;
    let setting = Setting {
        numbers: least.numbers(args.finer),
        limits: Limits::PLAN,
        tested_from: least.tested_from,
        threads: folders.threads,
        dials: DialsOf::EveryDayAlike,
        bends: NO_BENDS.clone(),
        form: Some(form),
    };
    let bending = spread(folders.threads, &listing.days, |day| {
        let judged = held.judged(day).ok()?;
        Some(bending(&judged, setting.numbers.times_every))
    });
    let bending: Vec<Bending> = bending.into_iter().flatten().collect();
    let last = listing.days.iter().map(|day| day.day().date.year()).max();
    let least = (setting.numbers.least_days, setting.numbers.redraws);
    let lines = lines(&bending, setting.tested_from..=last.unwrap_or(0), least);
    let made_with = |line: Option<Line>| -> Made {
        let of = |group: Later| {
            let days = listing.days.iter();
            let days = days.filter(|day| Later::of(day.day().days_left) == Some(group));
            let days: Vec<&FreeDay> = days.collect();
            let bends = line.map(|line| bends_of_a_line(&lines, (line, group)));
            let setting = Setting {
                bends: bends.unwrap_or(NO_BENDS.clone()),
                ..setting.clone()
            };
            (group, made_from(&days, &setting, |day| held.judged(day)))
        };
        Later::ALL.into_iter().map(of).collect()
    };
    let its_own = made_with(None);
    let [one_line, each_its_own] = Line::ALL.map(|line| made_with(Some(line)));
    let read = spread(folders.threads, &listing.days, |day| {
        let of = *day.day();
        let year = of.date.year();
        let shared = chosen.rule.for_year(year);
        let shared = shared.ok_or_else(|| (of.date, NO_RULE.to_string()))?;
        let judged = held.judged(day).map_err(|reason| (of.date, reason))?;
        let group = Later::of(of.days_left);
        let of = |made| of_the_year(made, (form, group?, year));
        let numbers = Numbers {
            shared,
            its_own: of(&its_own),
            lines: [&one_line, &each_its_own].map(of),
        };
        let every = setting.numbers.start_every;
        let as_the_rule_has_it = later_day(&judged, every, numbers);
        let judged = judged.at_its_real_forwards();
        Ok([as_the_rule_has_it, later_day(&judged, every, numbers)])
    });
    let unlisted = listing.left_out.iter();
    let mut left_out: LeftOut = unlisted
        .map(|(date, reason)| (*date, reason.name().to_string()))
        .collect();
    let mut days: Vec<LaterDay> = Vec::new();
    let mut at_the_real_forward: Vec<LaterDay> = Vec::new();
    for found in read {
        match found {
            Ok([day, knowing]) => {
                days.push(day);
                at_the_real_forward.push(knowing);
            }
            Err(reason) => left_out.push(reason),
        }
    }
    let is_later = |day: &LaterDay| Later::of(day.errors.days_left).is_some();
    let (days, last_two): (Vec<LaterDay>, Vec<LaterDay>) = days.into_iter().partition(is_later);
    if days.is_empty() {
        let why = json!({
            "days": reasons(&left_out),
            "clock": reasons(&held.clock_left_out),
        });
        return Err(format!(
            "no free day with 2 or more days left could be read: {why}"
        ));
    }
    let mut bending = bending;
    bending.retain(|day| chosen.rule.for_year(day.date.year()).is_some());
    let found = Found {
        form,
        made: [&its_own, &one_line, &each_its_own],
        lines: &lines,
        days: &days,
        last_two: &last_two,
        at_the_real_forward: &at_the_real_forward,
        bending: &bending,
        trading: held.trading(),
    };
    let found = later_json(&found, &setting.limits, setting.numbers.redraws);
    let outside = |group: &Value| {
        let of = |held: &Value| held["missed_in_one_direction"]["outside_luck"]["shared"].clone();
        json!({
            "as_the_rule_has_it": of(group),
            "at_the_real_forward": of(&group["at_the_real_forward"]),
        })
    };
    let groups = found["groups"].as_object().into_iter().flatten();
    let outside: Map<String, Value> = groups
        .map(|(name, group)| (name.clone(), outside(group)))
        .collect();
    let mut report = head(folders);
    report.insert(MARKS.to_string(), json!(setting.limits.sha256()));
    report.insert("underlying".to_string(), json!(Index::Nifty.name()));
    report.insert("rule".to_string(), judged_rule(&chosen));
    report.insert("inputs".to_string(), json!(held.inputs(&listing.days)));
    report.insert("left_out".to_string(), json!(reasons(&left_out)));
    if args.finer {
        report.insert(DRIFT_APART.to_string(), json!(FINER));
    }
    let right = "a_right_rule_holds_the_marks_in";
    let said = json!({
        "days": days.len(),
        right: found[right],
        "to_be_judged": found["to_be_judged"],
        "outside_luck": outside,
        "the_second_line": found["the_second_line"],
        "vm_hwm_kib": peak_rss_kib(),
    });
    add(&mut report, read_with(&held));
    add(&mut report, found);
    write_json(&folder.path().join("later.json"), &report).map_err(unwritten)?;
    let done = folder.finish().map_err(unwritten)?;
    let mut all = Map::new();
    all.insert("out".to_string(), json!(done.display().to_string()));
    add(&mut all, said);
    Ok((COMPLETE, Value::Object(all)))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/check_whatif/later.rs"]
pub(crate) mod tests;
