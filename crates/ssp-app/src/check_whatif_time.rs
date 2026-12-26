use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{Least, add, begin, head, held, read_with, unwritten, write};
use crate::cli_whatif::TimeArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::alone::Tried;
use ssp_core::whatif::decay::{NEAR, Part, add_the_nights, decay_of};
use ssp_core::whatif::decay_report::{decay_csv, decay_json};
use ssp_core::whatif::measure::LeftOut;
use ssp_core::whatif::nights::{evening, morning};
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::threads::spread;
use ssp_core::whatif::times::{day_times, made_in_two_passes};

pub(crate) fn timed(args: &TimeArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let folder = begin(folders, None)?;
    let held = held(folders, &rows, args.underlying, least)?;
    let listing = held.free_days();
    let mut near = listing.days;
    near.retain(|day| NEAR.contains(&day.day().days_left));
    let unlisted = listing.left_out.iter();
    let mut left_out: LeftOut = unlisted
        .map(|(date, reason)| (*date, reason.name().to_string()))
        .collect();
    let (numbers, threads) = (&least.numbers, folders.threads);
    let tried = Tried::drifts_after(numbers, &Part::JUDGED_AFTER);
    let alone = made_in_two_passes((numbers, threads), &tried, |tried| {
        let read = spread(threads, &near, |day| {
            let judged = held.judged(day).ok()?;
            Some(day_times(&judged, numbers, tried))
        });
        read.into_iter().flatten().collect()
    });
    let alone_in = |year: i32, after, group| {
        let made = alone.iter().find(|times| times.year == year)?;
        made.at(after, group).map(|made| made.alone())
    };
    let read = spread(threads, &near, |day| {
        let judged = held
            .judged(day)
            .map_err(|reason| (day.day().date, reason))?;
        let year = judged.day.date.year();
        let found = decay_of(&judged, |after, group| alone_in(year, after, group));
        Ok((found, evening(&judged), morning(&judged)))
    });
    let (mut days, mut evenings, mut mornings) = (Vec::new(), Vec::new(), Vec::new());
    for found in read {
        match found {
            Ok((day, evening, morning)) => {
                days.push(day);
                evenings.extend(evening);
                mornings.extend(morning);
            }
            Err(reason) => left_out.push(reason),
        }
    }
    add_the_nights(&mut days, &evenings, &mornings, held.trading());
    if days.is_empty() {
        let why = json!({
            "days": reasons(&left_out),
            "clock": reasons(&held.clock_left_out),
        });
        return Err(format!(
            "no free day with 0 or 1 day left could be read: {why}"
        ));
    }
    let found = decay_json(&days, &alone, numbers.redraws);
    let outcomes = ["parts", "parts_with_drift"].map(|tried| outcomes(&found, tried));
    let taken = found["taken"].clone();
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(args.underlying.name()));
    report.insert("inputs".to_string(), json!(held.inputs(&near)));
    report.insert("left_out".to_string(), json!(reasons(&left_out)));
    add(&mut report, read_with(&held));
    add(&mut report, found);
    write_json(&folder.path().join("time.json"), &report).map_err(unwritten)?;
    write(&folder, "time.csv", &decay_csv(&days))?;
    let done = folder.finish().map_err(unwritten)?;
    let said = json!({
        "out": done.display().to_string(),
        "days": days.len(),
        "rule_used": report["rule_used"],
        "outcomes": outcomes[0],
        "outcomes_with_drift": outcomes[1],
        "taken": taken,
        "vm_hwm_kib": peak_rss_kib(),
    });
    Ok((COMPLETE, said))
}

fn outcomes(found: &Value, tried: &str) -> Value {
    let [rest, many] = ["back_where_it_was", "over_many_days"].map(|figure| {
        let mut counts = Map::new();
        let parts = found[tried].as_array().into_iter().flatten();
        for part in parts.filter(|part| part["rule"] == found["rule_used"]) {
            if let Some(outcome) = part[figure]["outcome"].as_str() {
                let count = counts.get(outcome).and_then(Value::as_u64).unwrap_or(0);
                counts.insert(outcome.to_string(), json!(count + 1));
            }
        }
        counts
    });
    json!({"back_where_it_was": rest, "over_many_days": many})
}

#[cfg(test)]
#[path = "../../../tests/unit/app/check_whatif_time.rs"]
mod tests;
