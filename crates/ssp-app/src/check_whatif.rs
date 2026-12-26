use crate::admin_rows::{AdminRows, read_admin_rows};
use crate::check::{COMPLETE, REFUSED};
use crate::cli_whatif::{ExamArgs, Folders, MeasureArgs, SpreadsArgs, WhatIfArgs};
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::results::folder::PartialFolder;
use ssp_core::results::json::write_json;
use ssp_core::whatif::clock::LeastDays;
use ssp_core::whatif::days::Index;
use ssp_core::whatif::form::Form;
use ssp_core::whatif::held::{Held, Tables};
use ssp_core::whatif::inputs::Inputs;
use ssp_core::whatif::limits::Limits;
use ssp_core::whatif::lock::{Asked, Question, RULE_FILE, open};
use ssp_core::whatif::marks::{Mark, Scope};
use ssp_core::whatif::measure::{LeftOut, Measured, Setting, examine, measure};
use ssp_core::whatif::nights::nights_csv;
use ssp_core::whatif::numbers::Numbers;
use ssp_core::whatif::own::own_csv;
use ssp_core::whatif::quotes::{JUDGED_SPREAD, QuotePermit};
use ssp_core::whatif::report::{days_csv, examined_json, gaps_csv, measured_json, reasons};
use ssp_core::whatif::rule::{ChosenRule, FIRST_VERSION};
use ssp_core::whatif::spreads::{spreads_csv, spreads_json};
use ssp_core::whatif::threads::spread;
use std::io::{self, Write};
use std::path::Path;
use time::{Date, OffsetDateTime};

const ABOUT_THE_CLOSE: &str = "in the months of the closing auction, 2026-08-03 to 2026-12-06, \
    the close is 15:15. The options already look to the auction then, and their forward can stand \
    well away from the index. Part of the error at the close is that gap (gaps.csv), and it is \
    the same for every rule";

const VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Least {
    pub clock_days: LeastDays,
    pub numbers: Numbers,
}

pub fn run_whatif(args: &WhatIfArgs, out: &mut impl Write) -> u8 {
    let plan = Least {
        clock_days: LeastDays::PLAN,
        numbers: Numbers::plan(),
    };
    run_with(args, &plan, out)
}

pub(crate) fn run_with(args: &WhatIfArgs, least: &Least, out: &mut impl Write) -> u8 {
    let done = match args {
        WhatIfArgs::Measure(args) => measured(args, least),
        WhatIfArgs::Exam(args) => examined(args, least),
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
    let folder = begin(folders, None)?;
    let held = held(folders, &rows, args.underlying, least)?;
    let setting = Setting {
        numbers: least.numbers.clone(),
        limits: match args.without_settled {
            true => Limits::WITHOUT_SETTLED,
            false => Limits::PLAN,
        },
        threads: folders.threads,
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
    add(&mut report, judged_by(&setting.limits));
    report.insert("underlying".to_string(), json!(args.underlying.name()));
    report.insert("inputs".to_string(), json!(inputs));
    add(&mut report, read_with(&held));
    add(&mut report, measured_json(&found, &events));
    let names: Vec<&str> = Form::all().map(Form::name).collect();
    write_json(&folder.path().join("measure.json"), &report).map_err(unwritten)?;
    write(&folder, "days.csv", &days_csv(&found.errors, &names))?;
    write(&folder, "gaps.csv", &gaps_csv(&found.errors))?;
    write(&folder, "own.csv", &own_csv(&found.own))?;
    write(&folder, "nights.csv", &nights_csv(&found.nights))?;
    let chosen = found.choice.as_ref().map(|choice| choice.form);
    if let Some(form) = chosen.filter(|_| args.choose) {
        rule_of(&found, form, folders, &setting.limits, inputs)
            .write(&folder.path().join(RULE_FILE))
            .map_err(|error| error.to_string())?;
    }
    let done = folder.finish().map_err(unwritten)?;
    let said = json!({
        "out": done.display().to_string(),
        "judged": found.looked.len(),
        "tested": found.errors.len(),
        "form": chosen.map(Form::name),
        "marks": passed(&found.marks),
        "vm_hwm_kib": peak_rss_kib(),
    });
    Ok((COMPLETE, said))
}

fn rule_of(
    found: &Measured,
    form: Form,
    folders: &Folders,
    limits: &Limits,
    inputs: Inputs,
) -> ChosenRule {
    ChosenRule {
        version: FIRST_VERSION,
        made_on: Index::Nifty.name().to_string(),
        form,
        commit: folders.commit.clone(),
        code_version: VERSION.to_string(),
        marks_sha256: limits.sha256(),
        marks_passed: found.marks.iter().all(|mark| mark.passed),
        inputs,
        years: ChosenRule::dials_of(form, &found.years),
    }
}

fn examined(args: &ExamArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let events = events(&rows, args.question.index())?;
    let (rule, limits) = chosen(&args.rule)?;
    let mut held = held(folders, &rows, args.question.index(), least)?;
    if let Some(archive) = &args.archive {
        held = held.with_quotes(archive.clone())?;
    }
    let ready = held.ready(args.question, &rule);
    let question = args.question.name();
    let same_admin_rows = rows.sha256 == rule.inputs.admin_sha256;
    let said = |opened: bool| {
        json!({
            "question": question,
            "opened": opened,
            "admin_rows_are_the_rule_s": same_admin_rows,
            "days": ready.days,
            "ready": ready.ready,
            "not_ready": reasons(&ready.not_ready),
        })
    };
    if ready.ready == 0 {
        return Ok((REFUSED, said(false)));
    }
    if !args.open {
        return Ok((COMPLETE, said(false)));
    }
    let folder = begin(folders, args.archive.as_deref())?;
    let asked = Asked {
        at: OffsetDateTime::now_utc(),
        commit: folders.commit.clone(),
        marks_sha256: limits.sha256(),
    };
    let beside = args.rule.parent().unwrap_or(Path::new("."));
    let opened = open(args.question, asked, beside).map_err(|error| error.to_string())?;
    let listing = held.opened_days(&opened);
    held.read_evenings(&listing.days, folders.threads);
    let setting = Setting {
        numbers: least.numbers.clone(),
        limits,
        threads: folders.threads,
    };
    let scope = match args.question {
        Question::RuleSensex => Some(Scope::Sensex),
        Question::Rule2024 => Some(Scope::Year2024),
        _ => None,
    };
    let quoted = args.archive.is_some();
    let mut found = examine(
        &listing.days,
        (&rule, scope),
        &setting,
        |day| match quoted {
            true => held.quoted(day),
            false => held.judged(day),
        },
    );
    let unlisted = listing.left_out.into_iter();
    found
        .left_out
        .extend(unlisted.map(|(date, reason)| (date, reason.name().to_string())));
    let mut report = head(folders);
    add(&mut report, judged_by(&setting.limits));
    report.insert("question".to_string(), json!(question));
    report.insert("rule_version".to_string(), json!(rule.version));
    report.insert("form".to_string(), json!(rule.form.name()));
    let inputs = match quoted {
        true => held.quoted_inputs(&listing.days),
        false => held.inputs(&listing.days),
    };
    report.insert("inputs".to_string(), json!(inputs));
    report.insert(
        "admin_rows_are_the_rule_s".to_string(),
        json!(same_admin_rows),
    );
    add(&mut report, read_with(&held));
    if quoted {
        report.insert("widest_spread".to_string(), json!(JUDGED_SPREAD));
        report.insert("about_the_close".to_string(), json!(ABOUT_THE_CLOSE));
    }
    add(&mut report, examined_json(&found, &events));
    write_json(&folder.path().join("exam.json"), &report).map_err(unwritten)?;
    write(&folder, "days.csv", &days_csv(&found.errors, &["rule"]))?;
    write(&folder, "gaps.csv", &gaps_csv(&found.errors))?;
    folder.finish().map_err(unwritten)?;
    let mut said = said(true);
    said["judged"] = json!(found.errors.len());
    said["marks"] = json!(passed(&found.marks));
    Ok((COMPLETE, said))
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
    let inputs = held.quoted_inputs(&listing.days);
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

fn chosen(path: &Path) -> Result<(ChosenRule, Limits), String> {
    let refused = |why: &str| format!("{}: {why}", path.display());
    if path.file_name().is_none_or(|name| name != RULE_FILE) {
        return Err(refused("a chosen rule is a file named rule.json"));
    }
    let rule = ChosenRule::read(path).map_err(|error| refused(&error.to_string()))?;
    if !rule.marks_passed {
        return Err(refused(
            "it failed a mark on the free days, so the locks stay shut",
        ));
    }
    let known = [Limits::PLAN, Limits::WITHOUT_SETTLED];
    let limits = known
        .into_iter()
        .find(|limits| limits.sha256() == rule.marks_sha256)
        .ok_or_else(|| refused("it was chosen by other marks than this code's"))?;
    Ok((rule, limits))
}

fn held<'a>(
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

fn read_with(held: &Held<'_>) -> Value {
    json!({
        "files_skipped": held.files_skipped,
        "clock": {
            "days": held.days_of_the_clock(),
            "left_out": reasons(&held.clock_left_out),
            "nights_left_out": reasons(&held.clock_nights_left_out),
            "missed": held.clock_missed,
        },
    })
}

fn events(rows: &AdminRows, index: Index) -> Result<Vec<(Date, String)>, String> {
    let named = |name: &Option<String>| name.as_ref().is_none_or(|name| name == index.name());
    let held = rows.market_events()?.into_iter();
    let held = held.filter(|event| named(&event.underlying));
    Ok(held.map(|event| (event.date, event.kind)).collect())
}

fn head(folders: &Folders) -> Map<String, Value> {
    let mut report = Map::new();
    report.insert("commit".to_string(), json!(folders.commit));
    report.insert("version".to_string(), json!(VERSION));
    report
}

fn judged_by(limits: &Limits) -> Value {
    json!({
        "marks_sha256": limits.sha256(),
        "settled_options": match limits.settled_options_count {
            true => "counted",
            false => "left_out",
        },
    })
}

fn add(report: &mut Map<String, Value>, found: Value) {
    if let Value::Object(found) = found {
        report.extend(found);
    }
}

fn passed(marks: &[Mark]) -> Map<String, Value> {
    let each = marks.iter();
    each.map(|mark| (mark.name.to_string(), json!(mark.passed)))
        .collect()
}

fn begin(folders: &Folders, archive: Option<&Path>) -> Result<PartialFolder, String> {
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

fn write(folder: &PartialFolder, name: &str, text: &str) -> Result<(), String> {
    std::fs::write(folder.path().join(name), text).map_err(unwritten)
}

fn unwritten(error: impl std::fmt::Display) -> String {
    format!("the results could not be written: {error}")
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif.rs"]
mod tests;
