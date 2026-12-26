use crate::admin_rows::{AdminRows, read_admin_rows};
use crate::check::{COMPLETE, REFUSED};
use crate::check_whatif_bend::bent;
use crate::check_whatif_bent::{BESIDE, bent_rule};
use crate::check_whatif_exam::examined;
use crate::check_whatif_past::past;
use crate::check_whatif_peak::peaked;
use crate::check_whatif_time::timed;
use crate::cli_whatif::{Folders, MeasureArgs, SpreadsArgs, WhatIfArgs};
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::results::folder::PartialFolder;
use ssp_core::results::json::write_json;
use ssp_core::whatif::bends_read::NO_BENDS;
use ssp_core::whatif::clock::LeastDays;
use ssp_core::whatif::days::Index;
use ssp_core::whatif::form::Form;
use ssp_core::whatif::held::{Held, Tables};
use ssp_core::whatif::inputs::Inputs;
use ssp_core::whatif::limits::Limits;
use ssp_core::whatif::lock::RULE_FILE;
use ssp_core::whatif::marks::Mark;
use ssp_core::whatif::measure::{LeftOut, Measured, Setting, TESTED_FROM, measure};
use ssp_core::whatif::memory::YearsMemory;
use ssp_core::whatif::nights::nights_csv;
use ssp_core::whatif::numbers::Numbers;
use ssp_core::whatif::own::own_csv;
use ssp_core::whatif::quotes::QuotePermit;
use ssp_core::whatif::report::{days_csv, gaps_csv, measured_json, reasons};
use ssp_core::whatif::rule::{ChosenRule, FIRST_VERSION};
use ssp_core::whatif::spreads::{spreads_csv, spreads_json};
use ssp_core::whatif::threads::spread;
use ssp_core::whatif::versions::DialsOf;
use std::io::{self, Write};
use std::path::Path;
use time::Date;

pub(crate) const VERSION: &str = env!("CARGO_PKG_VERSION");
pub(crate) const MARKS: &str = "marks_sha256";
pub(crate) const DRIFT_APART: &str = "the_drift_in_steps_of";
pub(crate) const FINER: f64 = 0.01;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Least {
    pub clock_days: LeastDays,
    pub numbers: Numbers,
    pub tested_from: i32,
}

impl Least {
    pub(crate) fn numbers(&self, finer: bool) -> Numbers {
        Numbers {
            finer,
            ..self.numbers.clone()
        }
    }
}

pub fn run_whatif(args: &WhatIfArgs, out: &mut impl Write) -> u8 {
    let plan = Least {
        clock_days: LeastDays::PLAN,
        numbers: Numbers::plan(),
        tested_from: TESTED_FROM,
    };
    run_with(args, &plan, out)
}

pub(crate) fn run_with(args: &WhatIfArgs, least: &Least, out: &mut impl Write) -> u8 {
    let done = match args {
        WhatIfArgs::Measure(args) => measured(args, least),
        WhatIfArgs::Time(args) => timed(args, least),
        WhatIfArgs::Bend(args) => bent(args, least),
        WhatIfArgs::Exam(args) => examined(args, least),
        WhatIfArgs::Peak(args) => peaked(args, least),
        WhatIfArgs::Past(folders) => past(folders),
        WhatIfArgs::Spreads(args) => counted(args, least),
    };
    let said = done.and_then(|(code, said)| {
        say(&said, out).map_err(|error| format!("the report could not be written: {error}"))?;
        Ok(code)
    });
    said.unwrap_or_else(|error| {
        tracing::error!("check whatif: {error}");
        REFUSED
    })
}

fn say(said: &Value, out: &mut impl Write) -> io::Result<()> {
    serde_json::to_writer_pretty(&mut *out, said)?;
    writeln!(out)?;
    out.flush()
}

fn measured(args: &MeasureArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let events = events(&rows, args.underlying)?;
    let bent = args.bent.as_ref().map(bent_rule).transpose()?;
    let folder = begin(folders, None)?;
    let held = held(folders, &rows, args.underlying, &of_the_clock(args, least))?;
    let setting = Setting {
        numbers: least.numbers(args.finer),
        limits: Limits::PLAN,
        tested_from: least.tested_from,
        threads: folders.threads,
        dials: match args.dials_remember {
            true => DialsOf::EachYearsMemory,
            false => DialsOf::EveryDayAlike,
        },
        bends: bent
            .as_ref()
            .map_or(NO_BENDS.clone(), |bent| bent.bends.clone()),
        form: bent.as_ref().map(|bent| bent.form),
    };
    let listing = held.free_days();
    let mut found = measure(held.trading(), &listing.days, &setting, |day| {
        held.judged(day)
    });
    let unlisted = listing.left_out.into_iter();
    found
        .left_out
        .extend(unlisted.map(|(date, reason)| (date, reason.name().to_string())));
    if found.looked.is_empty() {
        let why = json!({
            "days": reasons(&found.left_out),
            "clock": reasons(&held.clock_left_out),
        });
        return Err(format!("no free day could be judged: {why}"));
    }
    let inputs = held.inputs(&listing.days);
    let mut report = head(folders);
    report.insert(MARKS.to_string(), json!(setting.limits.sha256()));
    report.insert("underlying".to_string(), json!(args.underlying.name()));
    report.insert("inputs".to_string(), json!(inputs));
    let alike = json!(args.clock_all_alike);
    report.insert("clock_kept_all_alike".to_string(), alike);
    if args.finer {
        report.insert(DRIFT_APART.to_string(), json!(FINER));
    }
    if let Some(bent) = &bent {
        report.insert("bends_sha256".to_string(), json!(bent.bends.sha256()));
        report.insert("form_of_the_rule".to_string(), json!(bent.rule_sha256));
        let beside = bent.beside_today((&found.kept, &setting), &held, &listing.days);
        report.insert(BESIDE.to_string(), beside);
    }
    add(&mut report, read_with(&held));
    add(&mut report, measured_json(&found, &events));
    let names: Vec<&str> = Form::all().map(Form::name).collect();
    write_json(&folder.path().join("measure.json"), &report).map_err(unwritten)?;
    write(&folder, "days.csv", &days_csv(&found.kept.errors, &names))?;
    let beside = days_csv(&found.beside.errors, &names);
    write(&folder, "days_beside.csv", &beside)?;
    write(&folder, "gaps.csv", &gaps_csv(&found.kept.errors))?;
    write(&folder, "own.csv", &own_csv(&found.own))?;
    write(&folder, "nights.csv", &nights_csv(&found.nights))?;
    let chosen = found.kept.choice.as_ref().map(|choice| choice.form);
    let no_marks = no_marks(&found);
    let ruled = chosen.filter(|_| args.choose && no_marks.is_none());
    if let Some(form) = ruled {
        let bends = setting.bends.sha256().map(str::to_string);
        rule_of(&found, form, folders, (&setting.limits, bends), inputs)
            .write(&folder.path().join(RULE_FILE))
            .map_err(|error| error.to_string())?;
    }
    let done = folder.finish().map_err(unwritten)?;
    let mut said = json!({
        "out": done.display().to_string(),
        "judged": found.looked.len(),
        "tested": found.kept.errors.len(),
        "dials_of": found.kept.dials.name(),
        "form": chosen.map(Form::name),
        "marks": passed(&found.kept.marks),
        "beside": {
            "dials_of": found.beside.dials.name(),
            "form": found.beside.choice.as_ref().map(|choice| choice.form.name()),
            "marks": passed(&found.beside.marks),
        },
        "no_marks": no_marks,
        "vm_hwm_kib": peak_rss_kib(),
    });
    if bent.is_some() {
        said[BESIDE] = report[BESIDE]["answer"].clone();
    }
    let code = match args.choose && ruled.is_none() {
        true => REFUSED,
        false => COMPLETE,
    };
    Ok((code, said))
}

fn of_the_clock(args: &MeasureArgs, least: &Least) -> Least {
    let mut least = least.clone();
    if args.clock_all_alike {
        least.clock_days.scored = usize::MAX;
    }
    least
}

fn no_marks(found: &Measured) -> Option<String> {
    if found.kept.choice.is_none() {
        return Some("no day could be tested, so no form was chosen".to_string());
    }
    let years = found.untested_years.iter().map(i32::to_string);
    let years: Vec<String> = years.collect();
    (!years.is_empty()).then(|| {
        format!(
            "{} is a test year of the plan and none of its days was tested: see left_out, and \
             the clock's",
            years.join(", ")
        )
    })
}

fn rule_of(
    found: &Measured,
    form: Form,
    folders: &Folders,
    (limits, bends_sha256): (&Limits, Option<String>),
    inputs: Inputs,
) -> ChosenRule {
    ChosenRule {
        version: FIRST_VERSION,
        made_on: Index::Nifty.name().to_string(),
        form,
        commit: folders.commit.clone(),
        code_version: VERSION.to_string(),
        marks_sha256: limits.sha256(),
        marks_passed: found.kept.marks.iter().all(|mark| mark.passed),
        inputs,
        bends_sha256,
        years: ChosenRule::dials_of(form, &found.kept.years),
    }
}

fn counted(args: &SpreadsArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let folder = begin(folders, Some(&args.archive))?;
    let held = held(folders, &rows, args.underlying, least)?.with_quotes(args.archive.clone())?;
    let listing = held.spread_days();
    let unlisted = listing.left_out.iter();
    let mut left_out: LeftOut = unlisted
        .map(|(date, reason)| (*date, reason.name().to_string()))
        .collect();
    let read = spread(folders.threads, &listing.days, |day| {
        held.spreads(day).map_err(|reason| (day.day().date, reason))
    });
    let mut days = Vec::new();
    for found in read {
        match found {
            Ok(day) => days.push(day),
            Err(reason) => left_out.push(reason),
        }
    }
    if days.is_empty() {
        let why = json!(reasons(&left_out));
        return Err(format!("no day's bid and ask could be read: {why}"));
    }
    let found = spreads_json(&days);
    let cells = found["cells"].as_array().map_or(0, Vec::len);
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(args.underlying.name()));
    let inputs = held.quoted_inputs(&listing.days)?;
    report.insert("inputs".to_string(), json!(inputs));
    report.insert("left_out".to_string(), json!(reasons(&left_out)));
    add(&mut report, read_with(&held));
    add(&mut report, found);
    write_json(&folder.path().join("spreads.json"), &report).map_err(unwritten)?;
    write(&folder, "spreads.csv", &spreads_csv(&days))?;
    let done = folder.finish().map_err(unwritten)?;
    let said = json!({
        "out": done.display().to_string(),
        "days": days.len(),
        "cells": cells,
        "vm_hwm_kib": peak_rss_kib(),
    });
    Ok((COMPLETE, said))
}

pub(crate) fn held<'a>(
    folders: &Folders,
    rows: &'a AdminRows,
    index: Index,
    least: &Least,
) -> Result<Held<'a>, String> {
    let tables = Tables {
        sessions: &rows.sessions,
        rates: &rows.rates,
        holidays: &rows.holidays,
        admin_sha256: &rows.sha256,
    };
    let root = folders.candles.clone();
    Held::read(root, index, tables, least.clock_days, folders.threads)
        .map_err(|error| error.to_string())
}

pub(crate) fn read_with(held: &Held<'_>) -> Value {
    json!({
        "files_skipped": held.files_skipped,
        "clock": {
            "days": held.days_of_the_clock(),
            "left_out": reasons(&held.clock_left_out),
            "nights_left_out": reasons(&held.clock_nights_left_out),
            "missed": held.clock_missed,
            "memory": held.memories_of_the_clock().iter().map(remembered).collect::<Vec<Value>>(),
        },
    })
}

fn remembered(year: &YearsMemory) -> Value {
    let misses = year.mean_misses.iter();
    json!({
        "year": year.year,
        "memory": year.memory.name(),
        "days_scored": year.days_scored,
        "days_not_scored": year.days_not_scored,
        "averaging_opens": year.averaging_opens,
        "mean_misses": misses
            .map(|(memory, miss)| (memory.name(), json!(miss)))
            .collect::<Map<String, Value>>(),
    })
}

pub(crate) fn events(rows: &AdminRows, index: Index) -> Result<Vec<(Date, String)>, String> {
    let named = |name: &Option<String>| name.as_ref().is_none_or(|name| name == index.name());
    let held = rows.market_events()?.into_iter();
    let held = held.filter(|event| named(&event.underlying));
    Ok(held.map(|event| (event.date, event.kind)).collect())
}

pub(crate) fn head(folders: &Folders) -> Map<String, Value> {
    let mut report = Map::new();
    report.insert("commit".to_string(), json!(folders.commit));
    report.insert("version".to_string(), json!(VERSION));
    report
}

pub(crate) fn add(report: &mut Map<String, Value>, found: Value) {
    if let Value::Object(found) = found {
        report.extend(found);
    }
}

pub(crate) fn passed(marks: &[Mark]) -> Map<String, Value> {
    let each = marks.iter();
    each.map(|mark| (mark.name.to_string(), json!(mark.passed)))
        .collect()
}

pub(crate) fn begin(folders: &Folders, archive: Option<&Path>) -> Result<PartialFolder, String> {
    let out = &folders.out;
    let name = out.file_name().and_then(|name| name.to_str());
    let name = name.ok_or_else(|| format!("{} names no folder to write", out.display()))?;
    let parent = match out.parent() {
        Some(parent) if parent.as_os_str().is_empty() => Path::new("."),
        Some(parent) => parent,
        None => return Err(format!("{} names no folder to write", out.display())),
    };
    let read = [Some(&*folders.candles), archive].into_iter().flatten();
    for root in read {
        if lies_in(parent, root) {
            let (out, root) = (out.display(), root.display());
            return Err(format!("--out {out} lies in {root}, which is only read"));
        }
    }
    PartialFolder::create(parent, name).map_err(unwritten)
}

fn lies_in(folder: &Path, root: &Path) -> bool {
    let whole = |path: &Path| std::path::absolute(path).ok()?.canonicalize().ok();
    let Some(root) = whole(root) else {
        return false;
    };
    let held = std::path::absolute(folder).ok();
    let held = held.as_deref().map(Path::ancestors).into_iter().flatten();
    let held = held.filter_map(whole).next();
    held.is_some_and(|held| held.starts_with(root))
}

pub(crate) fn write(folder: &PartialFolder, name: &str, text: &str) -> Result<(), String> {
    std::fs::write(folder.path().join(name), text).map_err(unwritten)
}

pub(crate) fn unwritten(error: impl std::fmt::Display) -> String {
    format!("the results could not be written: {error}")
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_reports.rs"]
mod report_tests;
