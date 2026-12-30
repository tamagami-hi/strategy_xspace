use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{Least, VERSION, add, begin, head, held, unwritten, write};
use crate::check_whatif_events::read_events;
use crate::check_whatif_exam::{chosen, judged_rule, past_sha256};
use crate::check_whatif_paths_exam::examined_paths;
use crate::check_whatif_shares::read_movers;
use crate::cli_whatif::PathsArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::results::json::write_json;
use ssp_core::whatif::answered::Method;
use ssp_core::whatif::behind::Form;
use ssp_core::whatif::choice::{CHOSEN_ON, Choice, choose};
use ssp_core::whatif::closes::{CLOSES_FILE, closes_csv};
use ssp_core::whatif::days::{FreeDay, Index};
use ssp_core::whatif::judging::{
    Answered, DECIDES, Judging, LIKE, VARIANTS, form_name, vix_limits,
};
use ssp_core::whatif::looking::{Asks, ToLookAt};
use ssp_core::whatif::monthly::held_against_the_next_expiry;
use ssp_core::whatif::offered::{OFFERED_FILE, Offered};
use ssp_core::whatif::one_day::Around;
use ssp_core::whatif::parts::{Part, Parts, parts_of};
use ssp_core::whatif::past_file::read_past;
use ssp_core::whatif::past_table::PastTable;
use ssp_core::whatif::paths::Dice;
use ssp_core::whatif::paths_report::{Judged, judged};
use ssp_core::whatif::planned::Planned;
use ssp_core::whatif::priced_seen::EXPIRY_DAY_CLOSES_BY;
use ssp_core::whatif::ranges::THIRDS;
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::seen::{Seen, day_seen};
use ssp_core::whatif::threads::spread;
use std::path::Path;
use std::time::Instant;
use time::Date;

const TRIED: Form = LIKE;
const FREE_DAYS: &str = "free_days.json";
const QUESTION: &str = "paths_on_free_days";
const BLIND: [&str; 2] = ["blind.json", "blind_key.json"];

pub(crate) struct Days<'a> {
    pub(crate) judging: Judging<'a>,
    pub(crate) candles: &'a Path,
    pub(crate) threads: usize,
}

impl Days<'_> {
    fn open(&self, day: &FreeDay) -> Result<CandleReplayDay, String> {
        let date = day.day().date;
        let open = ToLookAt::day(day.index(), date);
        let open = open.ok_or_else(|| format!("{date} is shut"))?;
        open.by_the_minute(self.candles)
    }

    fn first_choice(&self, days: &[FreeDay]) -> Choice {
        let of_years = days.iter().copied();
        let of_years: Vec<FreeDay> = of_years
            .filter(|day| CHOSEN_ON.contains(&day.day().date.year()))
            .collect();
        let found = spread(self.threads, &of_years, |day| {
            let read = self.open(day);
            read.map_or_else(
                |_| Vec::new(),
                |read| self.judging.on(&read, (&VARIANTS, &[DECIDES]), day_seen),
            )
        });
        let found: Vec<Answered<Option<Seen>>> = found.into_iter().flatten().collect();
        let of = |form: Form| {
            let of_form = found.iter().filter(|day| day.form == form);
            let seen = of_form.filter_map(|day| day.found.clone().ok()?);
            (form, seen.collect())
        };
        choose(VARIANTS.into_iter().map(of).collect())
    }

    fn parts(&self, days: &[FreeDay], form: Form, asked: &[Part]) -> Vec<Answered<Parts>> {
        self.parts_of_each(days, (form, asked), |day| (day.day().date, self.open(day)))
    }

    pub(crate) fn parts_of_each<D: Sync>(
        &self,
        days: &[D],
        (form, asked): (Form, &[Part]),
        open: impl Fn(&D) -> (Date, Result<CandleReplayDay, String>) + Sync,
    ) -> Vec<Answered<Parts>> {
        let found = spread(self.threads, days, |day| match open(day) {
            (_, Ok(read)) => parts_of(&self.judging, &read, (form, asked)),
            (date, Err(why)) => vec![Answered {
                date,
                form,
                start: DECIDES,
                found: Err(why),
            }],
        });
        found.into_iter().flatten().collect()
    }
}

fn asked_days(args: &PathsArgs, free: Vec<FreeDay>) -> Result<Vec<FreeDay>, String> {
    if args.days.is_empty() {
        let since = free.into_iter();
        let since = since.filter(|day| day.day().date.year() >= *CHOSEN_ON.start());
        return Ok(since.collect());
    }
    let find = |date: &Date| {
        let day = free.iter().find(|day| day.day().date == *date);
        day.copied().ok_or_else(|| format!("{date} is no free day"))
    };
    args.days.iter().map(find).collect()
}

fn first_line(args: &PathsArgs, choice: Option<&Choice>, found: Option<&Judged>) -> String {
    if !args.days.is_empty() {
        return format!(
            "A try on {} named days. It judges nothing.",
            args.days.len()
        );
    }
    let (Some(form), Some(found)) = (choice.and_then(|choice| choice.chosen), found) else {
        return "None of the four new forms passes the rule for a new force on 2020 to 2022, so none is judged."
            .to_string();
    };
    let said = |passes: bool| if passes { "holds" } else { "DOES NOT HOLD" };
    let (gate, later) = (found.gate.passes, found.later_years.passes);
    let prices = found.prices_hold.unwrap_or_default();
    let agree = match gate == later {
        true => "the years it was not chosen on say the same",
        false => "THE YEARS IT WAS NOT CHOSEN ON SAY THE OPPOSITE",
    };
    format!(
        "Gate B on the free days, {}: the paths' marks: {}; the prices' marks: {}; {agree}. {}{}",
        form_name(form),
        said(gate),
        said(prices),
        found.said_to_watch(),
        found.said_without_a_day(),
    )
}

fn answered(
    form: Form,
    found: &Judged,
    (version, limits): (u32, Option<[f64; 2]>),
    identity: [&str; 2],
) -> Value {
    let below = |third: usize| limits.and_then(|limits| limits.get(third).copied());
    let groups = THIRDS.iter().enumerate().map(|(third, name)| {
        json!({"group": name, "below_x100": below(third), "passed": found.thirds[third]})
    });
    json!({
        "question": QUESTION,
        "variant": form_name(form),
        "rule_sha256": identity[0],
        "past_sha256": identity[1],
        "code_version": VERSION,
        "expiry_day_closes_by": EXPIRY_DAY_CLOSES_BY,
        "passed": found.gate.passes && found.prices_hold == Some(true),
        "method": {
            "version": version,
            "run_minutes": form.run,
            "remembers": form.remembers,
            "one_size": form.one_size,
            "every_day": form.every_day,
            "like": form.like,
            "whole": form.whole,
            "like_smile": form.like_smile,
            "own_clock": form.own_clock,
            "like_morning": form.like_morning,
        },
        "monthly_half_hour_passed": found.last_half == Some(true),
        "vix_groups": groups.collect::<Vec<Value>>(),
    })
}

pub(crate) fn judged_paths(args: &PathsArgs, least: &Least) -> Result<(u8, Value), String> {
    if let Some(exam) = &args.exam {
        return examined_paths(args, exam, least);
    }
    let began = Instant::now();
    let (folders, index) = (&args.folders, Index::Nifty);
    let rows = read_admin_rows(&folders.admin)?;
    let chosen = chosen(&args.rule)?;
    let folder = begin(folders, None)?;
    let past_sha256 = past_sha256(&args.past)?;
    let table = PastTable::of(&read_past(&args.past).map_err(|error| error.to_string())?);
    let held = held(folders, &rows, index, least)?;
    let listing = held.free_days();
    let days = asked_days(args, listing.days)?;
    let given = args.events.as_deref();
    let given = given.map(|path| read_events(path, index)).transpose()?;
    let shares = args.shares.as_deref();
    let shares = shares.map(|folder| read_movers(folder, &table));
    let (movers, shares_sha256) = shares.transpose()?.unzip();
    let movers = movers.unwrap_or_default();
    let nothing = Planned::default();
    let planned = given.as_ref().map_or(&nothing, |given| &given.planned);
    let around = Around {
        known: held.known(),
        table: &table,
        recent: &folders.candles,
        asks: Asks::ToJudge,
    };
    let work = Days {
        judging: Judging {
            around,
            rule: &chosen.rule,
            dice: Dice {
                seed: args.seed,
                paths: args.paths,
                least_past_days: least.past_days,
            },
            planned,
            movers: &movers,
        },
        candles: &folders.candles,
        threads: folders.threads,
    };
    let is_a_try = !args.days.is_empty();
    let choice = (!is_a_try).then(|| work.first_choice(&days));
    let form = match &choice {
        None => Some(args.variant.unwrap_or(TRIED)),
        Some(choice) => choice.chosen,
    };
    let parts = form.map(|form| work.parts(&days, form, &args.parts));
    let closes = parts.as_deref().and_then(closes_csv);
    let found = parts.map(|parts| judged(&parts, &args.parts));
    let first = first_line(args, choice.as_ref(), found.as_ref());
    let mut report = Map::new();
    report.insert("first_line".to_string(), json!(first));
    report.extend(head(folders));
    report.insert("question".to_string(), json!(QUESTION));
    report.insert("is_a_try".to_string(), json!(is_a_try));
    report.insert("underlying".to_string(), json!(index.name()));
    report.insert("rule".to_string(), judged_rule(&chosen));
    report.insert("past_sha256".to_string(), json!(past_sha256));
    report.insert("admin_sha256".to_string(), json!(rows.sha256));
    report.insert("shares_sha256".to_string(), json!(shares_sha256));
    report.insert("events".to_string(), json!(given.map(|given| given.told)));
    let same = rows.sha256 == chosen.rule.inputs.admin_sha256;
    report.insert("admin_rows_are_the_rule_s".to_string(), json!(same));
    report.insert("paths".to_string(), json!(args.paths));
    report.insert("seed".to_string(), json!(args.seed));
    report.insert("variant".to_string(), json!(form.map(form_name)));
    report.insert("days_asked".to_string(), json!(days.len()));
    let unlisted = listing.left_out.into_iter();
    let unlisted: Vec<(Date, String)> = unlisted
        .map(|(date, reason)| (date, reason.name().to_string()))
        .collect();
    report.insert(
        "not_free_or_not_whole".to_string(),
        json!(reasons(&unlisted)),
    );
    let monthly = held_against_the_next_expiry(&table, (index, around.known.trading));
    report.insert("monthly_expiries".to_string(), monthly);
    if let Some(choice) = &choice {
        report.insert("choice".to_string(), choice.json());
    }
    if let Some(found) = &found {
        add(&mut report, found.json.clone());
    }
    write_json(&folder.path().join("paths.json"), &report).map_err(unwritten)?;
    let rests_on = choice.as_ref().map(Choice::says_what_it_rests_on);
    let each = choice.iter().flat_map(Choice::says_what_each_does);
    let levels = found.as_ref().and_then(|found| found.levels.clone());
    let said = std::iter::once(first.clone()).chain(rests_on);
    let said = said.chain(each).chain(levels);
    let said: String = said.map(|line| format!("{line}\n")).collect();
    write(&folder, "paths.txt", &said)?;
    if let Some(closes) = &closes {
        write(&folder, CLOSES_FILE, closes)?;
    }
    let blind = found.as_ref().and_then(|found| found.blind.as_ref());
    for (name, held) in BLIND.into_iter().zip(blind.into_iter().flatten()) {
        write_json(&folder.path().join(name), held).map_err(unwritten)?;
    }
    let a_share = found.as_ref().map(|found| found.a_share.clone());
    if let Some((form, holds)) = form.zip(a_share.filter(|holds| !holds.tested.is_empty())) {
        let asked = (
            index,
            Method::of(&chosen.rule, form),
            chosen.sha256.as_str(),
        );
        let offered = Offered::of(asked, days.len(), holds);
        write_json(&folder.path().join(OFFERED_FILE), &offered).map_err(unwritten)?;
    }
    if let (Some(form), Some(found), false) = (form, &found, is_a_try) {
        let limits = vix_limits(&table, Date::MAX, least.past_days);
        let identity = [chosen.sha256.as_str(), past_sha256.as_str()];
        let answered = answered(form, found, (chosen.rule.version, limits), identity);
        write_json(&folder.path().join(FREE_DAYS), &answered).map_err(unwritten)?;
    }
    let done = folder.finish().map_err(unwritten)?;
    let gate = found.as_ref().map(|found| &found.gate);
    Ok((
        COMPLETE,
        json!({
            "first_line": first,
            "out": done.display().to_string(),
            "variant": form.map(form_name),
            "days_asked": days.len(),
            "missing": gate.map(|gate| &gate.missing),
            "failed": gate.map(|gate| &gate.failed),
            "seconds": began.elapsed().as_secs(),
            "vm_hwm_kib": peak_rss_kib(),
        }),
    ))
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_paths.rs"]
mod tests;
