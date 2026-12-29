use crate::admin_rows::read_admin_rows;
use crate::check::{COMPLETE, REFUSED};
use crate::check_whatif::{Least, VERSION, add, begin, head, held, unwritten, write};
use crate::check_whatif_exam::{chosen, judged_rule, past_sha256, refusal};
use crate::check_whatif_paths::Days;
use crate::cli_whatif::{PathsArgs, PathsExam};
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::answered::{self, ANSWERED_FILE, Method};
use ssp_core::whatif::behind::Form;
use ssp_core::whatif::held::Tables;
use ssp_core::whatif::judging::{Judging, form_name, form_named};
use ssp_core::whatif::lock::{OpenedDay, Permit, sha256_hex};
use ssp_core::whatif::looking::{Asks, ToLookAt};
use ssp_core::whatif::one_day::Around;
use ssp_core::whatif::openings::{Asked, may_open, open};
use ssp_core::whatif::parts::Part;
use ssp_core::whatif::past::PastMinute;
use ssp_core::whatif::past_days::read_day;
use ssp_core::whatif::past_file::read_past;
use ssp_core::whatif::past_table::PastTable;
use ssp_core::whatif::paths::Dice;
use ssp_core::whatif::paths_report::{Judged, judged};
use ssp_core::whatif::planned::Planned;
use ssp_core::whatif::priced_seen::EXPIRY_DAY_CLOSES_BY;
use ssp_core::whatif::ranges::marks_asked;
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::threads::spread;
use std::path::Path;
use time::{Date, OffsetDateTime};

const PARTS: [Part; 3] = [Part::Marks, Part::Prices, Part::Pin];

struct Answer {
    form: Form,
    sha256: String,
}

fn answer(path: &Path, [rule, past]: [&str; 2]) -> Result<Answer, String> {
    let refused = |why: &str| format!("{}: {why}", path.display());
    let bytes = std::fs::read(path).map_err(|error| refused(&error.to_string()))?;
    let held: Value =
        serde_json::from_slice(&bytes).map_err(|error| refused(&error.to_string()))?;
    if held["passed"] != json!(true) {
        return Err(refused(
            "the paths did not hold on the free days, so the locks stay shut",
        ));
    }
    let same = [
        ("rule", "rule_sha256", rule),
        ("past", "past_sha256", past),
        ("build", "code_version", VERSION),
        ("close", "expiry_day_closes_by", EXPIRY_DAY_CLOSES_BY),
    ];
    if let Some((what, ..)) = same.iter().find(|(_, key, now)| held[key] != json!(now)) {
        return Err(refused(&format!("it was answered with another {what}")));
    }
    let named = held["variant"].as_str().unwrap_or_default();
    let form = form_named(named);
    Ok(Answer {
        form: form.ok_or_else(|| refused("it names no variant"))?,
        sha256: sha256_hex(&bytes),
    })
}

fn first_line(exam: &PathsExam, found: &Judged, days: usize) -> String {
    let said = |passes: bool| if passes { "hold" } else { "DO NOT HOLD" };
    format!(
        "{} on {days} days: the paths' marks {}; the prices' marks {}. {}{}",
        exam.question.name(),
        said(found.gate.passes),
        said(found.prices_hold.unwrap_or_default()),
        found.said_to_watch(),
        found.said_without_a_day(),
    )
}

fn with_the_opened(
    mut past: Vec<PastMinute>,
    days: &[OpenedDay<'_>],
    (candles, tables, threads): (&Path, Tables<'_>, usize),
) -> PastTable {
    let read = spread(threads, days, |day| read_day(candles, day, tables));
    past.extend(read.into_iter().flatten().flat_map(|(rows, _)| rows));
    past.sort_by_key(|row| (row.date, row.minute));
    PastTable::of(&past)
}

pub(crate) fn examined_paths(
    args: &PathsArgs,
    exam: &PathsExam,
    least: &Least,
) -> Result<(u8, Value), String> {
    let (folders, index) = (&args.folders, exam.question.index());
    let rows = read_admin_rows(&folders.admin)?;
    let chosen = chosen(&args.rule)?;
    let past_sha256 = past_sha256(&args.past)?;
    let answer = answer(&exam.answered, [&chosen.sha256, &past_sha256])?;
    let held = held(folders, &rows, index, least)?;
    let ready = held.ready(exam.question, &chosen.rule);
    let refused = refusal(&ready);
    let said = |opened: bool| {
        json!({
            "question": exam.question.name(),
            "opened": opened,
            "refused": refused,
            "variant": form_name(answer.form),
            "days": ready.days,
            "ready": ready.ready,
            "not_ready": reasons(&ready.not_ready),
        })
    };
    if refused.is_some() {
        return Ok((REFUSED, said(false)));
    }
    let asked = Asked {
        at: OffsetDateTime::now_utc(),
        commit: folders.commit.clone(),
        code_version: VERSION.to_string(),
        rule_sha256: chosen.sha256.clone(),
        marks_sha256: sha256_hex(format!("{} {}", marks_asked(), answer.sha256).as_bytes()),
        inputs: held.asked_inputs(exam.question)?,
    };
    if let Some(record) = &exam.openings {
        may_open(exam.question, asked.clone(), record).map_err(|error| error.to_string())?;
    }
    let Some(record) = exam.openings.as_ref().filter(|_| exam.open) else {
        return Ok((COMPLETE, said(false)));
    };
    let folder = begin(folders, None)?;
    let past = read_past(&args.past).map_err(|error| error.to_string())?;
    let opened = open(exam.question, asked, record).map_err(|error| error.to_string())?;
    let listing = held.opened_days(&opened);
    let tables = Tables {
        sessions: &rows.sessions,
        rates: &rows.rates,
        holidays: &rows.holidays,
        admin_sha256: &rows.sha256,
    };
    let from = (folders.candles.as_path(), tables, folders.threads);
    let shut = PastTable::of(&past);
    let table = with_the_opened(past, &listing.days, from);
    let dice = Dice {
        seed: args.seed,
        paths: args.paths,
        least_past_days: least.past_days,
    };
    let judge = |table: &PastTable| {
        let around = Around {
            known: held.known(),
            table,
            recent: &folders.candles,
            asks: Asks::Opened(&opened),
        };
        let days = Days {
            judging: Judging {
                around,
                rule: &chosen.rule,
                dice,
                planned: &Planned::default(),
                movers: &[],
            },
            candles: &folders.candles,
            threads: folders.threads,
        };
        let read = |day: &OpenedDay<'_>| {
            let read = ToLookAt::opened(day).by_the_minute(&folders.candles);
            (day.date(), read)
        };
        judged(
            &days.parts_of_each(&listing.days, (answer.form, &PARTS), read),
            &PARTS,
        )
    };
    let (found, beside) = (judge(&table), judge(&shut));
    let first = first_line(exam, &found, listing.days.len());
    let passed = found.gate.passes && found.prices_hold == Some(true);
    let mut report = Map::new();
    report.insert("first_line".to_string(), json!(first));
    report.extend(head(folders));
    let unlisted = listing.left_out.iter();
    let unlisted: Vec<(Date, String)> = unlisted
        .map(|(date, reason)| (*date, reason.name().to_string()))
        .collect();
    for (name, value) in [
        ("question", json!(exam.question.name())),
        ("opening", json!(opened.opening())),
        ("rule", judged_rule(&chosen)),
        ("past_sha256", json!(past_sha256)),
        ("answered_sha256", json!(answer.sha256)),
        ("variant", json!(form_name(answer.form))),
        ("paths", json!(args.paths)),
        ("seed", json!(args.seed)),
        ("passed", json!(passed)),
        ("days_opened", json!(listing.days.len())),
        ("not_opened_or_not_whole", json!(reasons(&unlisted))),
        ("drawn_from_the_days_before_the_year_alone", beside.json),
    ] {
        report.insert(name.to_string(), value);
    }
    add(&mut report, found.json);
    write_json(&folder.path().join("exam.json"), &report).map_err(unwritten)?;
    write(&folder, "exam.txt", &format!("{first}\n"))?;
    let answered = [answered::Answer {
        question: exam.question,
        method: Method::of(&chosen.rule, answer.form),
        rule_sha256: chosen.sha256.clone(),
        passed,
    }];
    let answered = serde_json::to_string_pretty(&answered).map_err(unwritten)?;
    write(&folder, ANSWERED_FILE, &format!("{answered}\n"))?;
    let done = folder.finish().map_err(unwritten)?;
    let mut said = said(true);
    said["first_line"] = json!(first);
    said["out"] = json!(done.display().to_string());
    said["missing"] = json!(found.gate.missing);
    said["failed"] = json!(found.gate.failed);
    said["vm_hwm_kib"] = json!(peak_rss_kib());
    Ok((COMPLETE, said))
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_paths_exam.rs"]
mod tests;
