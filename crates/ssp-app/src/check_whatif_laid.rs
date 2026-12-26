use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{Least, MARKS, add, begin, head, held, read_with, unwritten, write};
use crate::check_whatif_exam::{Chosen, chosen, judged_rule};
use crate::cli_whatif::LaidArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::days::{FreeDay, Index};
use ssp_core::whatif::decay::NEAR;
use ssp_core::whatif::decay_report::decay_csv;
use ssp_core::whatif::held::Held;
use ssp_core::whatif::laid::{Block, LaidDay, Rules};
use ssp_core::whatif::laid_report::{Dated, counted, laid_csv, told};
use ssp_core::whatif::limits::Limits;
use ssp_core::whatif::measure::LeftOut;
use ssp_core::whatif::report::{days_csv, reasons};
use ssp_core::whatif::threads::spread;

const RULE_NAMES: [&str; 2] = ["today", "new"];

struct Standing {
    days: Vec<(FreeDay, Dated)>,
    left_out: LeftOut,
}

fn standing(held: &Held<'_>, rules: &Rules<'_>) -> Standing {
    let listing = held.free_days();
    let unlisted = listing.left_out.iter();
    let mut left_out: LeftOut = unlisted
        .map(|(date, reason)| (*date, reason.name().to_string()))
        .collect();
    let mut near = listing.days;
    near.retain(|day| NEAR.contains(&day.day().days_left));
    let nifty = held.expiries_of(Index::Nifty, &near);
    let mut days = Vec::new();
    for free in near {
        let day = *free.day();
        let has_a_rule = rules.of_its_year(&day).map_err(str::to_string);
        match has_a_rule.and_then(|_| held.stands(&free)) {
            Ok(()) => days.push((free, (day, nifty.get(&day.date).copied()))),
            Err(reason) => left_out.push((day.date, reason)),
        }
    }
    Standing { days, left_out }
}

fn made_by(today: &Chosen, new: &Chosen) -> Value {
    let mut new_rule = judged_rule(new);
    new_rule["bends_sha256"] = json!(new.rule.bends_sha256);
    json!({
        "made_on": today.rule.made_on,
        "today": judged_rule(today),
        "new": new_rule,
    })
}

pub(crate) fn laid(args: &LaidArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let (today, new) = (chosen(&args.rule)?, chosen(&args.new_rule)?);
    let rules = Rules::of(&today.rule, &new.rule).map_err(|error| error.to_string())?;
    let folder = begin(folders, None)?;
    let index = args.on.index();
    let held = held(folders, &rows, index, least)?;
    let Standing { days, mut left_out } = standing(&held, &rules);
    let dated: Vec<Dated> = days.iter().map(|(_, dated)| *dated).collect();
    let counts = counted(args.on, &dated);
    if days.is_empty() {
        let why = json!({
            "days": reasons(&left_out),
            "clock": reasons(&held.clock_left_out),
        });
        return Err(format!(
            "no free day with 0 or 1 day left could be read: {why}"
        ));
    }
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(index.name()));
    let clock_of = index.clock_index().name();
    report.insert("clock_made_from".to_string(), json!(clock_of));
    report.insert("rules".to_string(), made_by(&today, &new));
    let same = rows.sha256 == today.rule.inputs.admin_sha256;
    report.insert("admin_rows_are_the_rule_s".to_string(), json!(same));
    report.insert("days_before_a_price_is_read".to_string(), counts.clone());
    let mut said = Map::new();
    said.insert("days_before_a_price_is_read".to_string(), counts);
    if args.count {
        report.insert("left_out".to_string(), json!(reasons(&left_out)));
        write_json(&folder.path().join("count.json"), &report).map_err(unwritten)?;
    } else {
        let numbers = &least.numbers;
        let read = spread(folders.threads, &days, |(free, (day, nifty))| {
            let named = |reason: String| (day.date, reason);
            let judged = held.judged(free).map_err(named)?;
            let laid = rules.laid(&judged, *nifty, numbers.start_every);
            laid.map_err(|reason| named(reason.to_string()))
        });
        let mut laid: Vec<LaidDay> = Vec::new();
        for found in read {
            match found {
                Ok(day) => laid.push(day),
                Err(reason) => left_out.push(reason),
            }
        }
        let limits = Limits::PLAN;
        let told = told(args.on, &laid, &limits, numbers.redraws);
        let free: Vec<FreeDay> = days.iter().map(|(free, _)| *free).collect();
        report.insert(MARKS.to_string(), json!(limits.sha256()));
        report.insert("inputs".to_string(), json!(held.inputs(&free)));
        report.insert("left_out".to_string(), json!(reasons(&left_out)));
        add(&mut report, read_with(&held));
        add(&mut report, told.report);
        write_json(&folder.path().join("laid.json"), &report).map_err(unwritten)?;
        let every = Block::of(laid.iter());
        write(&folder, "laid.csv", &laid_csv(args.on, &laid))?;
        write(&folder, "time.csv", &decay_csv(&every.in_time))?;
        write(&folder, "days.csv", &days_csv(&every.errors, &RULE_NAMES))?;
        add(&mut said, told.said);
    }
    let done = folder.finish().map_err(unwritten)?;
    said.insert("out".to_string(), json!(done.display().to_string()));
    said.insert("underlying".to_string(), json!(index.name()));
    said.insert("vm_hwm_kib".to_string(), json!(peak_rss_kib()));
    Ok((COMPLETE, Value::Object(said)))
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_laid.rs"]
mod tests;
