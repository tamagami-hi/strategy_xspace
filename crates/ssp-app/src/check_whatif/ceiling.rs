use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::later::{Made, of_the_year};
use crate::check_whatif::{
    DRIFT_APART, FINER, Least, add, begin, head, held, read_with, unwritten,
};
use crate::check_whatif_exam::{chosen, judged_rule};
use crate::cli_whatif::LaterArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::bends_read::NO_BENDS;
use ssp_core::whatif::ceiling::{CeilingDay, RULES, ceiling_day};
use ssp_core::whatif::ceiling_report::ceiling_json;
use ssp_core::whatif::days::{FreeDay, Index};
use ssp_core::whatif::errors::Dialled;
use ssp_core::whatif::form::Form;
use ssp_core::whatif::later::{First, Later};
use ssp_core::whatif::limits::Limits;
use ssp_core::whatif::make::{Ruled, YearRule};
use ssp_core::whatif::measure::{LeftOut, NO_RULE, Setting, made_from};
use ssp_core::whatif::numbers::{Learns, Numbers};
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::threads::spread;
use ssp_core::whatif::versions::DialsOf;

struct Refit {
    each: Made,
    of_all: Vec<YearRule>,
}

impl Refit {
    fn in_year(&self, form: Form, group: Option<Later>, year: i32) -> [Option<Ruled<'_>>; 2] {
        let Some(group) = group else {
            return [None, None];
        };
        let of_all = self.of_all.iter().find(|rule| rule.year == year);
        [
            of_the_year(&self.each, (form, group, year)),
            of_all.map(|rule| Ruled { form, rule }),
        ]
    }
}

pub(crate) fn ceiling(args: &LaterArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let chosen = chosen(&args.rule)?;
    let folder = begin(folders, None)?;
    let held = held(folders, &rows, Index::Nifty, least)?;
    let listing = held.free_days();
    let form = chosen.rule.form;
    let refit = |learns: Learns| -> Refit {
        let setting = Setting {
            numbers: Numbers {
                learns,
                redraws: 0,
                ..least.numbers(args.finer)
            },
            limits: Limits::PLAN,
            tested_from: least.tested_from,
            threads: folders.threads,
            dials: DialsOf::EveryDayAlike,
            bends: NO_BENDS.clone(),
            form: Some(form),
        };
        let teaches = |day: &&FreeDay| {
            let day = day.day();
            let is_judged = chosen.rule.for_year(day.date.year()).is_some();
            Later::of(day.days_left).is_some() && (is_judged || learns != Learns::FromEveryYear)
        };
        let days: Vec<&FreeDay> = listing.days.iter().filter(teaches).collect();
        let read = |day: &FreeDay| Ok(held.judged(day)?.at_its_real_forwards());
        let made = |days: &[&FreeDay]| made_from(days, &setting, read);
        let its = |group: Later| {
            let its = |day: &&FreeDay| Later::of(day.day().days_left) == Some(group);
            let its: Vec<&FreeDay> = days.iter().copied().filter(its).collect();
            (group, made(&its))
        };
        Refit {
            each: Later::ALL.into_iter().map(its).collect(),
            of_all: made(&days),
        }
    };
    let refit = [Learns::FromTheOtherYears, Learns::FromEveryYear].map(refit);
    let every = least.numbers(args.finer).start_every;
    let read = spread(folders.threads, &listing.days, |day| {
        let of = *day.day();
        let year = of.date.year();
        let shared = chosen.rule.for_year(year);
        let shared = shared.ok_or_else(|| (of.date, NO_RULE.to_string()))?;
        let judged = held.judged(day).map_err(|reason| (of.date, reason))?;
        let group = Later::of(of.days_left);
        let [others, own] = refit
            .each_ref()
            .map(|refit| refit.in_year(form, group, year));
        let each = [others[0], own[0], others[1], own[1]];
        let each = each.map(|rule| First::of(rule, shared));
        let [others, own, of_all_others, of_all_own] = &each;
        let dialled: [&dyn Dialled; RULES] = [&shared, others, own, of_all_others, of_all_own];
        let as_it_is = ceiling_day(&judged, every, &dialled);
        let judged = judged.at_its_real_forwards();
        Ok([as_it_is, ceiling_day(&judged, every, &dialled)])
    });
    let unlisted = listing.left_out.iter();
    let mut left_out: LeftOut = unlisted
        .map(|(date, reason)| (*date, reason.name().to_string()))
        .collect();
    let (mut as_it_is, mut knowing): (Vec<CeilingDay>, Vec<CeilingDay>) = Default::default();
    for found in read {
        match found {
            Ok([day, knows]) => {
                as_it_is.push(day);
                knowing.push(knows);
            }
            Err(reason) => left_out.push(reason),
        }
    }
    let found = ceiling_json(&as_it_is, &knowing);
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(Index::Nifty.name()));
    report.insert("rule".to_string(), judged_rule(&chosen));
    report.insert("inputs".to_string(), json!(held.inputs(&listing.days)));
    report.insert("left_out".to_string(), json!(reasons(&left_out)));
    if args.finer {
        report.insert(DRIFT_APART.to_string(), json!(FINER));
    }
    let said = json!({
        "days": as_it_is.len(),
        "asked_for": found["asked_for"],
        "a_search_is_built": found["a_search_is_built"],
        "because_of": found["because_of"],
        "vm_hwm_kib": peak_rss_kib(),
    });
    add(&mut report, read_with(&held));
    add(&mut report, found);
    write_json(&folder.path().join("ceiling.json"), &report).map_err(unwritten)?;
    let done = folder.finish().map_err(unwritten)?;
    let mut all = Map::new();
    all.insert("out".to_string(), json!(done.display().to_string()));
    add(&mut all, said);
    Ok((COMPLETE, Value::Object(all)))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/check_whatif/ceiling.rs"]
mod tests;
