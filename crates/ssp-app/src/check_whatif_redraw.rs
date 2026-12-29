use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{Least, add, begin, head, held, unwritten, write};
use crate::check_whatif_exam::{chosen, judged_rule, past_sha256};
use crate::cli_whatif::RedrawArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::clock::unix_second;
use ssp_core::results::json::write_json;
use ssp_core::whatif::behind::Form;
use ssp_core::whatif::days::Index;
use ssp_core::whatif::how_many::paths_for;
use ssp_core::whatif::judge;
use ssp_core::whatif::known::NotKnown;
use ssp_core::whatif::looking::{Asks, ToLookAt};
use ssp_core::whatif::measure::NO_RULE;
use ssp_core::whatif::one_day::{self, OneDay};
use ssp_core::whatif::past_file::read_past;
use ssp_core::whatif::past_table::PastTable;
use ssp_core::whatif::paths::Dice;
use ssp_core::whatif::picture::{asked, picture};
use ssp_core::whatif::picture_report::Told;
use ssp_core::whatif::played::PlayedDay;
use ssp_core::whatif::rule::InYear;
use ssp_core::whatif::spot::MINUTE;
use std::time::Instant;
use time::Time;

pub(crate) const FORM: Form = Form {
    remembers: true,
    ..Form::plain(120)
};

struct Around<'a> {
    known: judge::Known<'a>,
    table: PastTable,
    rule: InYear<'a>,
    least_past_days: usize,
}

struct Page {
    name: String,
    json: Value,
    text: String,
    millis: Value,
}

pub(crate) fn redrawn(args: &RedrawArgs, least: &Least) -> Result<(u8, Value), String> {
    let began = Instant::now();
    let (folders, index) = (&args.folders, Index::Nifty);
    let open = ToLookAt::day(index, args.day);
    let open = open.ok_or_else(|| format!("{} is shut: it is kept for a test", args.day))?;
    let rows = read_admin_rows(&folders.admin)?;
    let chosen = chosen(&args.rule)?;
    let rule = chosen.rule.for_day(args.day).ok_or(NO_RULE)?;
    let folder = begin(folders, args.archive.as_deref())?;
    let past = read_past(&args.past).map_err(|error| error.to_string())?;
    let held = held(folders, &rows, index, least)?;
    let around = Around {
        known: held.known(),
        table: PastTable::of(&past),
        rule,
        least_past_days: least.past_days,
    };
    let (pages, refused) = match &args.archive {
        Some(archive) => around.pages(args, &open.by_the_second(archive)?)?,
        None => around.pages(args, &open.by_the_minute(&folders.candles)?)?,
    };
    if pages.is_empty() {
        return Err(format!("no minute could be drawn: {}", json!(refused)));
    }
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(index.name()));
    report.insert("rule".to_string(), judged_rule(&chosen));
    report.insert("bends_sha256".to_string(), json!(chosen.rule.bends_sha256));
    report.insert("past_sha256".to_string(), json!(past_sha256(&args.past)?));
    report.insert("admin_sha256".to_string(), json!(rows.sha256));
    for page in &pages {
        let mut drawn = report.clone();
        add(&mut drawn, page.json.clone());
        let file = folder.path().join(format!("{}.json", page.name));
        write_json(&file, &drawn).map_err(unwritten)?;
        write(&folder, &format!("{}.txt", page.name), &page.text)?;
    }
    let done = folder.finish().map_err(unwritten)?;
    let millis = pages.iter();
    let millis = millis.map(|page| (page.name.clone(), page.millis.clone()));
    Ok((
        COMPLETE,
        json!({
            "out": done.display().to_string(),
            "drawn": pages.iter().map(|page| &page.name).collect::<Vec<&String>>(),
            "refused": refused,
            "milliseconds": millis.collect::<Map<String, Value>>(),
            "milliseconds_in_all": began.elapsed().as_millis() as u64,
            "vm_hwm_kib": peak_rss_kib(),
        }),
    ))
}

fn named(minute: Time) -> String {
    format!("{:02}-{:02}", minute.hour(), minute.minute())
}

impl Around<'_> {
    fn pages<D: PlayedDay>(
        &self,
        args: &RedrawArgs,
        day: &D,
    ) -> Result<(Vec<Page>, Map<String, Value>), String> {
        let around = one_day::Around {
            known: self.known,
            table: &self.table,
            recent: args.recent.as_ref().unwrap_or(&args.folders.candles),
            asks: Asks::ToLook,
        };
        let of = OneDay::of(day, around)?;
        let behind = of.behind(FORM).map_err(|reason| reason.to_string())?;
        let page = |minute: Time| -> Result<Page, NotKnown> {
            let known = of.known(unix_second(args.day, minute))?;
            let left = known.hours().close.saturating_sub(known.second()) / MINUTE;
            let dice = Dice {
                seed: args.seed,
                paths: args.paths.unwrap_or(paths_for(left as usize)),
                least_past_days: self.least_past_days,
            };
            let how = (dice, &asked(&known)[..], args.folders.threads);
            let picture = picture(&known, &behind, &self.rule, how)?;
            let [paths, prices] = picture.took.map(|took| took.as_millis() as u64);
            let told = Told {
                known: &known,
                behind: &behind,
                dialled: &self.rule,
                picture: &picture,
                day,
            };
            Ok(Page {
                name: named(minute),
                json: told.json(),
                text: told.text(),
                millis: json!({"drawn": dice.paths, "paths": paths, "prices": prices}),
            })
        };
        let (mut pages, mut refused) = (Vec::new(), Map::new());
        for minute in &args.minutes {
            match page(*minute) {
                Ok(page) => pages.push(page),
                Err(why) => {
                    refused.insert(named(*minute), json!(why.to_string()));
                }
            }
        }
        Ok((pages, refused))
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_redraw.rs"]
pub(crate) mod tests;
