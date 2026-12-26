use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{FINER, Least, add, begin, head, held, read_with, unwritten, write};
use crate::cli_whatif::BendArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::bend_report::{bend_csv, bend_json};
use ssp_core::whatif::bends::{BendsOfDay, bends_of, over_the_night};
use ssp_core::whatif::bends_made::{answer, made};
use ssp_core::whatif::bends_mean::by_the_mean;
use ssp_core::whatif::decay::NEAR;
use ssp_core::whatif::measure::LeftOut;
use ssp_core::whatif::nights::{evening, morning};
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::threads::spread;

const NUMBER_APART: &str = "the_number_in_steps_of";

pub(crate) fn bent(args: &BendArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let folder = begin(folders, None)?;
    let held = held(folders, &rows, args.underlying, least)?;
    let listing = held.free_days();
    let mut near = listing.days;
    near.retain(|day| NEAR.contains(&day.day().days_left));
    let numbers = &least.numbers(args.finer);
    let read = spread(folders.threads, &near, |day| {
        let judged = held
            .judged(day)
            .map_err(|reason| (day.day().date, reason))?;
        let found = bends_of(&judged, numbers.times_every, args.finer);
        Ok((found, evening(&judged), morning(&judged)))
    });
    let unlisted = listing.left_out.iter();
    let mut left_out: LeftOut = unlisted
        .map(|(date, reason)| (*date, reason.name().to_string()))
        .collect();
    let (mut days, mut evenings, mut mornings) = (Vec::new(), Vec::new(), Vec::new());
    for found in read {
        match found {
            Ok((day, evening, morning)) => {
                evenings.extend(evening.filter(|_| day.days_left == 1));
                mornings.extend(morning);
                days.push(day);
            }
            Err(reason) => left_out.push(reason),
        }
    }
    if days.is_empty() {
        let why = json!({
            "days": reasons(&left_out),
            "clock": reasons(&held.clock_left_out),
        });
        return Err(format!(
            "no free day with 0 or 1 day left could be read: {why}"
        ));
    }
    let count = days.len();
    let nights = evenings.iter();
    let nights = nights.filter_map(|evening| {
        let morning = evening.next(&mornings, held.trading())?;
        Some(over_the_night(evening, morning, args.finer))
    });
    let nights: Vec<BendsOfDay> = nights.collect();
    days.extend(nights);
    days.sort_by_key(|day| day.date);
    let years = made(&days, held.trading().dates(), numbers);
    let means = by_the_mean(&days, numbers);
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(args.underlying.name()));
    report.insert("inputs".to_string(), json!(held.inputs(&near)));
    report.insert("days".to_string(), json!(count));
    if args.finer {
        report.insert(NUMBER_APART.to_string(), json!(FINER));
    }
    report.insert("left_out".to_string(), json!(reasons(&left_out)));
    add(&mut report, read_with(&held));
    add(&mut report, bend_json(&days, &years, &means));
    write_json(&folder.path().join("bend.json"), &report).map_err(unwritten)?;
    write(&folder, "bend.csv", &bend_csv(&days, args.finer))?;
    let done = folder.finish().map_err(unwritten)?;
    let numbers = years.iter();
    let numbers = numbers.map(|held| json!({"year": held.year, "number": held.number()}));
    let mean = means.iter();
    let mean = mean.map(|held| json!({"year": held.year, "number": held.both.number}));
    let said = json!({
        "by_the_mean": mean.collect::<Vec<Value>>(),
        "out": done.display().to_string(),
        "days": count,
        "numbers": numbers.collect::<Vec<Value>>(),
        "answer": answer(&years).name(),
        "vm_hwm_kib": peak_rss_kib(),
    });
    Ok((COMPLETE, said))
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_bend.rs"]
mod tests;
