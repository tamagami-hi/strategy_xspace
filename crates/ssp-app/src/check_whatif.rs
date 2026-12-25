use crate::admin_rows::{AdminRows, read_admin_rows};
use crate::check::{COMPLETE, REFUSED};
use crate::cli_whatif::{ExamArgs, Folders, MeasureArgs, WhatIfArgs};
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::results::folder::PartialFolder;
use ssp_core::results::json::write_json;
use ssp_core::whatif::clock::LeastDays;
use ssp_core::whatif::days::Index;
use ssp_core::whatif::form::Form;
use ssp_core::whatif::held::{Held, Tables};
use ssp_core::whatif::limits::Limits;
use ssp_core::whatif::lock::{Asked, Question, RULE_FILE, open};
use ssp_core::whatif::marks::{Mark, Scope};
use ssp_core::whatif::measure::{Measured, Setting, examine, measure};
use ssp_core::whatif::nights::nights_csv;
use ssp_core::whatif::numbers::Numbers;
use ssp_core::whatif::own::own_csv;
use ssp_core::whatif::report::{days_csv, examined_json, measured_json, reasons};
use ssp_core::whatif::rule::{ChosenRule, FIRST_VERSION};
use std::io::{self, Write};
use std::path::Path;
use time::{Date, OffsetDateTime};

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
    let folder = begin(&folders.out)?;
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
    let mut found = measure(&held.known(), &listing.days, &setting, |day| {
        held.chain(day)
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
    let mut report = head(folders, &setting.limits);
    report.insert("underlying".to_string(), json!(args.underlying.name()));
    report.insert("inputs".to_string(), json!(inputs));
    report.insert(
        "clock".to_string(),
        json!({
            "days": held.days_of_the_clock(),
            "left_out": reasons(&held.clock_left_out),
        }),
    );
    add(
        &mut report,
        measured_json(&found, &events(&rows, args.underlying)),
    );
    let names: Vec<&str> = Form::all().map(Form::name).collect();
    write_json(&folder.path().join("measure.json"), &report).map_err(unwritten)?;
    write(&folder, "days.csv", &days_csv(&found.errors, &names))?;
    write(&folder, "own.csv", &own_csv(&found.own))?;
    write(&folder, "nights.csv", &nights_csv(&found.nights))?;
    let chosen = found.choice.as_ref().map(|choice| choice.form);
    if let Some(form) = chosen.filter(|_| args.choose) {
        rule_of(&found, form, folders, &setting.limits, inputs.sha256)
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
    inputs_sha256: String,
) -> ChosenRule {
    ChosenRule {
        version: FIRST_VERSION,
        made_on: Index::Nifty.name().to_string(),
        form,
        commit: folders.commit.clone(),
        marks_sha256: limits.sha256(),
        marks_passed: found.marks.iter().all(|mark| mark.passed),
        inputs_sha256,
        years: ChosenRule::dials_of(form, &found.years),
    }
}

fn examined(args: &ExamArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let (rule, limits) = chosen(&args.rule)?;
    let mut held = held(folders, &rows, args.question.index(), least)?;
    let ready = held.ready(args.question, &rule);
    let question = args.question.name();
    let said = |opened: bool| {
        json!({
            "question": question,
            "opened": opened,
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
    let folder = begin(&folders.out)?;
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
        Question::RuleSensex => Scope::Sensex,
        _ => Scope::Year2024,
    };
    let mut found = examine(
        &held.known(),
        &listing.days,
        (&rule, scope),
        &setting,
        |day| held.chain(day),
    );
    let unlisted = listing.left_out.into_iter();
    found
        .left_out
        .extend(unlisted.map(|(date, reason)| (date, reason.name().to_string())));
    let mut report = head(folders, &setting.limits);
    report.insert("question".to_string(), json!(question));
    report.insert("rule_version".to_string(), json!(rule.version));
    report.insert("form".to_string(), json!(rule.form.name()));
    report.insert("inputs".to_string(), json!(held.inputs(&listing.days)));
    add(
        &mut report,
        examined_json(&found, &events(&rows, args.question.index())),
    );
    write_json(&folder.path().join("exam.json"), &report).map_err(unwritten)?;
    write(&folder, "days.csv", &days_csv(&found.errors, &["rule"]))?;
    folder.finish().map_err(unwritten)?;
    let mut said = said(true);
    said["judged"] = json!(found.errors.len());
    said["marks"] = json!(passed(&found.marks));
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
    };
    let root = folders.candles.clone();
    Held::read(root, index, tables, least.clock_days, folders.threads)
        .map_err(|error| error.to_string())
}

fn events(rows: &AdminRows, index: Index) -> Vec<(Date, String)> {
    let named = |name: &Option<String>| name.as_ref().is_none_or(|name| name == index.name());
    let held = rows.events.iter().filter(|event| named(&event.underlying));
    held.map(|event| (event.date, event.kind.clone())).collect()
}

fn head(folders: &Folders, limits: &Limits) -> Map<String, Value> {
    let mut report = Map::new();
    report.insert("commit".to_string(), json!(folders.commit));
    report.insert("marks_sha256".to_string(), json!(limits.sha256()));
    let settled = match limits.settled_options_count {
        true => "counted",
        false => "left_out",
    };
    report.insert("settled_options".to_string(), json!(settled));
    report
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

fn begin(out: &Path) -> Result<PartialFolder, String> {
    let name = out.file_name().and_then(|name| name.to_str());
    let name = name.ok_or_else(|| format!("{} names no folder to write", out.display()))?;
    let parent = match out.parent() {
        Some(parent) if parent.as_os_str().is_empty() => Path::new("."),
        Some(parent) => parent,
        None => return Err(format!("{} names no folder to write", out.display())),
    };
    PartialFolder::create(parent, name).map_err(unwritten)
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
