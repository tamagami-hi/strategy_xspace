use crate::admin_rows::read_admin_rows;
use crate::check::{COMPLETE, REFUSED};
use crate::check_whatif::{
    Least, MARKS, VERSION, add, begin, events, head, held, passed, read_with, unwritten, write,
};
use crate::cli_whatif::ExamArgs;
use serde_json::{Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::bends_read::NO_BENDS;
use ssp_core::whatif::held::Ready;
use ssp_core::whatif::judge::NoDay;
use ssp_core::whatif::limits::Limits;
use ssp_core::whatif::lock::{Question, RULE_FILE, sha256_hex};
use ssp_core::whatif::marks::Scope;
use ssp_core::whatif::measure::{Setting, examine};
use ssp_core::whatif::openings::{Asked, may_open, open};
use ssp_core::whatif::past_file::past_files;
use ssp_core::whatif::quotes::JUDGED_SPREAD;
use ssp_core::whatif::report::{days_csv, examined_json, gaps_csv, reasons};
use ssp_core::whatif::rule::ChosenRule;
use ssp_core::whatif::versions::DialsOf;
use std::path::Path;
use time::{Date, OffsetDateTime};

const ABOUT_THE_CLOSE: &str = "in the months of the closing auction, 2026-08-03 to 2026-12-06, \
    the close is 15:15. The options already look to the auction then, and their forward can stand \
    well away from the index. Part of the error at the close is that gap (gaps.csv), and it is \
    the same for every rule";

const ABOUT_THE_AUCTION: &str = "the closing auction's weight in the clock rests on the auction \
    days of August 2026 alone, because locked days never teach the clock. From so few days it is \
    rough and can lie far from the true one. It is the same for every rule, and their order did \
    not change with it";
const MENDED_BY_A_ROW: [NoDay; 2] = [NoDay::NoSession, NoDay::NoRate];

pub(crate) struct Chosen {
    pub(crate) rule: ChosenRule,
    pub(crate) sha256: String,
}

pub(crate) fn examined(args: &ExamArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let events = events(&rows, args.question.index())?;
    let chosen = chosen(&args.rule)?;
    let mut held = held(folders, &rows, args.question.index(), least)?;
    if let Some(archive) = &args.archive {
        held = held.with_quotes(archive.clone())?;
    }
    let ready = held.ready(args.question, &chosen.rule);
    let refused = refusal(&ready);
    let question = args.question.name();
    let same_admin_rows = rows.sha256 == chosen.rule.inputs.admin_sha256;
    let studied = ready.read_for_study.iter().map(Date::to_string);
    let studied: Vec<String> = studied.collect();
    let said = |opened: bool| {
        json!({
            "question": question,
            "opened": opened,
            "refused": refused,
            "admin_rows_are_the_rule_s": same_admin_rows,
            "days": ready.days,
            "ready": ready.ready,
            "not_ready": reasons(&ready.not_ready),
            "read_for_study": studied,
        })
    };
    if refused.is_some() {
        return Ok((REFUSED, said(false)));
    }
    let inputs = held.asked_inputs(args.question)?;
    let asked = Asked {
        at: OffsetDateTime::now_utc(),
        commit: folders.commit.clone(),
        code_version: VERSION.to_string(),
        rule_sha256: chosen.sha256.clone(),
        marks_sha256: Limits::PLAN.sha256(),
        inputs: inputs.clone(),
    };
    let record = args.openings.as_deref();
    if let Some(record) = record {
        may_open(args.question, asked.clone(), record).map_err(|error| error.to_string())?;
    }
    let Some(record) = record.filter(|_| args.open) else {
        return Ok((COMPLETE, said(false)));
    };
    let folder = begin(folders, args.archive.as_deref())?;
    let opened = open(args.question, asked, record).map_err(|error| error.to_string())?;
    let listing = held.opened_days(&opened);
    held.read_evenings(&listing.days, folders.threads);
    let setting = Setting {
        numbers: least.numbers.clone(),
        limits: Limits::PLAN,
        tested_from: least.tested_from,
        threads: folders.threads,
        dials: DialsOf::EveryDayAlike,
        bends: NO_BENDS.clone(),
        form: None,
    };
    let scope = match args.question {
        Question::RuleSensex => Some(Scope::Sensex),
        Question::Rule2024 => Some(Scope::Year2024),
        _ => None,
    };
    let quoted = args.archive.is_some();
    let mut found = examine(
        &listing.days,
        (&chosen.rule, scope),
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
    let mut said = said(true);
    said["judged"] = json!(found.errors.len());
    if found.errors.is_empty() {
        said["refused"] = json!("no day could be judged, so there is no mark");
        said["left_out"] = json!(reasons(&found.left_out));
        return Ok((REFUSED, said));
    }
    let mut report = head(folders);
    report.insert(MARKS.to_string(), json!(setting.limits.sha256()));
    report.insert("question".to_string(), json!(question));
    report.insert("opening".to_string(), json!(opened.opening()));
    report.insert("rule".to_string(), judged_rule(&chosen));
    report.insert("inputs".to_string(), json!(inputs));
    let same = "admin_rows_are_the_rule_s".to_string();
    report.insert(same, json!(same_admin_rows));
    add(&mut report, read_with(&held));
    if quoted {
        report.insert("widest_spread".to_string(), json!(JUDGED_SPREAD));
        report.insert("about_the_close".to_string(), json!(ABOUT_THE_CLOSE));
        report.insert("about_the_auction".to_string(), json!(ABOUT_THE_AUCTION));
    }
    add(&mut report, examined_json(&found, &events));
    write_json(&folder.path().join("exam.json"), &report).map_err(unwritten)?;
    write(&folder, "days.csv", &days_csv(&found.errors, &["rule"]))?;
    write(&folder, "gaps.csv", &gaps_csv(&found.errors))?;
    folder.finish().map_err(unwritten)?;
    said["marks"] = json!(passed(&found.marks));
    Ok((COMPLETE, said))
}

pub(crate) fn refusal(ready: &Ready) -> Option<String> {
    if ready.ready == 0 {
        return Some("no day is ready".to_string());
    }
    let mended = |name: &str| MENDED_BY_A_ROW.iter().any(|reason| reason.name() == name);
    let mut mended = ready.not_ready.iter().filter(|(_, name)| mended(name));
    let (date, reason) = mended.next()?;
    Some(format!(
        "a row in the admin rows file would make {date} ready ({reason}), and the question is \
         opened once"
    ))
}

pub(crate) fn past_sha256(past: &Path) -> Result<String, String> {
    let of = |file: &Path| {
        let bytes = std::fs::read(file);
        bytes
            .map(|bytes| sha256_hex(&bytes))
            .map_err(|error| format!("{}: {error}", file.display()))
    };
    if !past.is_dir() {
        return of(past);
    }
    let files = past_files(past).map_err(|error| format!("{}: {error}", past.display()))?;
    let each: Vec<String> = files
        .iter()
        .map(|file| of(file))
        .collect::<Result<_, _>>()?;
    Ok(sha256_hex(each.concat().as_bytes()))
}

pub(crate) fn judged_rule(chosen: &Chosen) -> Value {
    let rule = &chosen.rule;
    json!({
        "sha256": chosen.sha256,
        "version": rule.version,
        "form": rule.form.name(),
        "commit": rule.commit,
        "code_version": rule.code_version,
        "inputs": rule.inputs,
    })
}

pub(crate) fn chosen(path: &Path) -> Result<Chosen, String> {
    let refused = |why: &str| format!("{}: {why}", path.display());
    if path.file_name().is_none_or(|name| name != RULE_FILE) {
        return Err(refused("a chosen rule is a file named rule.json"));
    }
    let bytes = std::fs::read(path).map_err(|error| refused(&format!("no rule: {error}")))?;
    let rule = ChosenRule::parse(&bytes).map_err(|error| refused(&error.to_string()))?;
    if !rule.marks_passed {
        return Err(refused(
            "it failed a mark on the free days, so the locks stay shut",
        ));
    }
    if rule.marks_sha256 != Limits::PLAN.sha256() {
        return Err(refused("it was chosen by other marks than this code's"));
    }
    Ok(Chosen {
        rule,
        sha256: sha256_hex(&bytes),
    })
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_exam.rs"]
mod tests;
