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
use ssp_core::whatif::later::{Bending, Later, LaterDay, Numbers, bending, later_day};
use ssp_core::whatif::later_report::{Found, later_json};
use ssp_core::whatif::limits::Limits;
use ssp_core::whatif::make::Ruled;
use ssp_core::whatif::measure::{LeftOut, NO_RULE, Setting, made_from};
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::threads::spread;
use ssp_core::whatif::versions::DialsOf;
use std::collections::BTreeMap;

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
    let its_own: BTreeMap<_, _> = Later::ALL
        .into_iter()
        .map(|group| {
            let days = listing.days.iter();
            let days = days.filter(|day| Later::of(day.day().days_left) == Some(group));
            let days: Vec<&FreeDay> = days.collect();
            (group, made_from(&days, &setting, |day| held.judged(day)))
        })
        .collect();
    let read = spread(folders.threads, &listing.days, |day| {
        let of = *day.day();
        let year = of.date.year();
        let shared = chosen.rule.for_year(year);
        let shared = shared.ok_or_else(|| (of.date, NO_RULE.to_string()))?;
        let judged = held.judged(day).map_err(|reason| (of.date, reason))?;
        let priced = Later::of(of.days_left).map(|group| {
            let rule = its_own[&group].iter().find(|rule| rule.year == year);
            let numbers = Numbers {
                shared,
                its_own: rule.map(|rule| Ruled { form, rule }),
            };
            later_day(&judged, setting.numbers.start_every, numbers)
        });
        Ok((priced, bending(&judged, setting.numbers.times_every)))
    });
    let unlisted = listing.left_out.iter();
    let mut left_out: LeftOut = unlisted
        .map(|(date, reason)| (*date, reason.name().to_string()))
        .collect();
    let (mut days, mut bends): (Vec<LaterDay>, Vec<Bending>) = Default::default();
    for found in read {
        match found {
            Ok((day, bend)) => {
                days.extend(day);
                bends.push(bend);
            }
            Err(reason) => left_out.push(reason),
        }
    }
    if days.is_empty() {
        let why = json!({
            "days": reasons(&left_out),
            "clock": reasons(&held.clock_left_out),
        });
        return Err(format!(
            "no free day with 2 or more days left could be read: {why}"
        ));
    }
    let found = Found {
        form,
        its_own: &its_own,
        days: &days,
        bending: &bends,
        trading: held.trading(),
    };
    let found = later_json(&found, &setting.limits, setting.numbers.redraws);
    let outside = |group: &Value| group["missed_in_one_direction"]["outside_luck"].clone();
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
mod tests;
