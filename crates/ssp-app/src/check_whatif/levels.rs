use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{Least, begin, head, held, unwritten, write};
use crate::check_whatif_exam::{chosen, judged_rule, past_sha256};
use crate::check_whatif_redraw::FORM;
use crate::cli_whatif::LevelsArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::cases::{Case, Told, answers_csv};
use ssp_core::whatif::days::Index;
use ssp_core::whatif::looking::{Asks, ToLookAt};
use ssp_core::whatif::measure::NO_RULE;
use ssp_core::whatif::one_day::{Around, OneDay};
use ssp_core::whatif::past_file::read_past;
use ssp_core::whatif::past_table::PastTable;
use ssp_core::whatif::rule::ChosenRule;
use ssp_core::whatif::threads::spread;
use std::collections::BTreeMap;
use std::path::Path;
use time::Date;

const SHUT: &str = "the_day_is_kept_for_a_test";

type Answer = Result<Told, String>;

struct Work<'a> {
    around: Around<'a>,
    rule: &'a ChosenRule,
    candles: &'a Path,
}

impl Work<'_> {
    fn day(&self, date: Date, cases: &[&Case]) -> Result<Vec<Answer>, String> {
        let open = ToLookAt::day(self.around.known.index, date);
        let open = open.ok_or(SHUT)?;
        let rule = self.rule.for_day(date).ok_or(NO_RULE)?;
        let day = open.by_the_minute(self.candles)?;
        let of = OneDay::of(&day, self.around)?;
        let behind = of.behind(FORM).map_err(|why| why.name().to_string())?;
        let told = cases.iter().map(|case| {
            let known = of.known(case.second);
            let known = known.map_err(|why| why.name().to_string())?;
            Ok(case.told((&known, &behind), &rule))
        });
        Ok(told.collect())
    }
}

pub(crate) fn levels(args: &LevelsArgs, least: &Least) -> Result<(u8, Value), String> {
    let (folders, index) = (&args.folders, Index::Nifty);
    let text = std::fs::read_to_string(&args.cases);
    let text = text.map_err(|error| format!("{}: {error}", args.cases.display()))?;
    let cases = Case::all(&text)?;
    if cases.is_empty() {
        return Err("the file names no case".to_string());
    }
    let rows = read_admin_rows(&folders.admin)?;
    let chosen = chosen(&args.rule)?;
    let folder = begin(folders, None)?;
    let past = read_past(&args.past).map_err(|error| error.to_string())?;
    let table = PastTable::of(&past);
    let held = held(folders, &rows, index, least)?;
    let work = Work {
        around: Around {
            known: held.known(),
            table: &table,
            recent: &folders.candles,
            asks: Asks::ToJudge,
        },
        rule: &chosen.rule,
        candles: &folders.candles,
    };
    let mut by_day: BTreeMap<Date, Vec<usize>> = BTreeMap::new();
    for (place, case) in cases.iter().enumerate() {
        by_day.entry(case.date).or_default().push(place);
    }
    let days: Vec<(Date, Vec<usize>)> = by_day.into_iter().collect();
    let found = spread(folders.threads, &days, |(date, places)| {
        let asked: Vec<&Case> = places.iter().map(|place| &cases[*place]).collect();
        work.day(*date, &asked)
    });
    let mut answers: BTreeMap<usize, Answer> = BTreeMap::new();
    for ((_, places), found) in days.iter().zip(found) {
        let refused = |why: &String| places.iter().map(|_| Err(why.clone())).collect();
        let found: Vec<Answer> = found.unwrap_or_else(|why| refused(&why));
        answers.extend(places.iter().copied().zip(found));
    }
    let answers: Vec<(Case, Answer)> = cases.into_iter().zip(answers.into_values()).collect();
    let answered = answers.iter().filter(|(_, answer)| answer.is_ok()).count();
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(index.name()));
    report.insert("rule".to_string(), judged_rule(&chosen));
    report.insert("past_sha256".to_string(), json!(past_sha256(&args.past)?));
    report.insert("admin_sha256".to_string(), json!(rows.sha256));
    report.insert("days".to_string(), json!(days.len()));
    report.insert("cases".to_string(), json!(answers.len()));
    report.insert("answered".to_string(), json!(answered));
    write_json(&folder.path().join("levels.json"), &report).map_err(unwritten)?;
    write(&folder, "levels.csv", &answers_csv(&answers))?;
    let done = folder.finish().map_err(unwritten)?;
    Ok((
        COMPLETE,
        json!({
            "out": done.display().to_string(),
            "days": days.len(),
            "cases": answers.len(),
            "answered": answered,
            "vm_hwm_kib": peak_rss_kib(),
        }),
    ))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/check_whatif/levels.rs"]
mod tests;
