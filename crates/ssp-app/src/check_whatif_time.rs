use crate::admin_rows::read_admin_rows;
use crate::check::COMPLETE;
use crate::check_whatif::{
    DRIFT_APART, FINER, Least, add, begin, head, held, read_with, unwritten, write,
};
use crate::check_whatif_bent::bends_in;
use crate::cli_whatif::TimeArgs;
use crate::peak::peak_rss_kib;
use serde_json::{Map, Value, json};
use ssp_core::results::json::write_json;
use ssp_core::whatif::alone::Tried;
use ssp_core::whatif::bends_in_time::{in_time, in_time_json};
use ssp_core::whatif::bends_read::{Bends, NO_BENDS};
use ssp_core::whatif::days::FreeDay;
use ssp_core::whatif::decay::{DecayOfDay, NEAR, Part, add_the_nights, decay_of};
use ssp_core::whatif::decay_report::{decay_csv, decay_json};
use ssp_core::whatif::held::Held;
use ssp_core::whatif::measure::LeftOut;
use ssp_core::whatif::nights::{evening, morning};
use ssp_core::whatif::numbers::Numbers;
use ssp_core::whatif::report::reasons;
use ssp_core::whatif::threads::spread;
use ssp_core::whatif::times::{Times, day_times, made_in_passes};
use ssp_core::whatif::two_clocks::clocks_json;

const WITH_THE_BEND: &str = "with_the_bend";

struct Proven {
    days: Vec<DecayOfDay>,
    alone: Vec<Times>,
    left_out: LeftOut,
}

pub(crate) fn timed(args: &TimeArgs, least: &Least) -> Result<(u8, Value), String> {
    let folders = &args.folders;
    let rows = read_admin_rows(&folders.admin)?;
    let bends = args.bends.as_deref().map(bends_in).transpose()?;
    let bends = bends.unwrap_or(NO_BENDS.clone());
    let folder = begin(folders, None)?;
    let held = held(folders, &rows, args.underlying, least)?;
    let listing = held.free_days();
    let mut near = listing.days;
    near.retain(|day| NEAR.contains(&day.day().days_left));
    let (numbers, threads) = (&least.numbers(args.finer), folders.threads);
    let making = (numbers, &bends, threads);
    let chosen = proven(&held, &near, making);
    let unlisted = listing.left_out.iter();
    let mut left_out: LeftOut = unlisted
        .map(|(date, reason)| (*date, reason.name().to_string()))
        .collect();
    left_out.extend(chosen.left_out);
    if chosen.days.is_empty() {
        let why = json!({
            "days": reasons(&left_out),
            "clock": reasons(&held.clock_left_out),
        });
        return Err(format!(
            "no free day with 0 or 1 day left could be read: {why}"
        ));
    }
    let mut report = head(folders);
    report.insert("underlying".to_string(), json!(args.underlying.name()));
    let clock_of = args.underlying.clock_index().name();
    report.insert("clock_made_from".to_string(), json!(clock_of));
    report.insert("inputs".to_string(), json!(held.inputs(&near)));
    report.insert("left_out".to_string(), json!(reasons(&left_out)));
    if args.finer {
        report.insert(DRIFT_APART.to_string(), json!(FINER));
    }
    add(&mut report, read_with(&held));
    let alike = proven(&held.on_every_day_alike(), &near, making);
    let mut found = decay_json(&chosen.days, &chosen.alone, numbers.redraws);
    let mut beside = decay_json(&alike.days, &alike.alone, numbers.redraws);
    let clocks = clocks_json(&chosen.days, &alike.days, numbers.redraws);
    let mut said = json!({
        "days": chosen.days.len(),
        "rule_used": found["rule_used"],
        "outcomes": outcomes(&found, "parts"),
        "outcomes_with_drift": outcomes(&found, "parts_with_drift"),
        "taken": found["taken"],
        "clocks": against(&clocks),
        "every_day_alike": {
            "outcomes": outcomes(&beside, "parts"),
            "taken": beside["taken"],
        },
    });
    if bends.are_given() {
        report.insert("bends_sha256".to_string(), json!(bends.sha256()));
        let bent = |days: &[DecayOfDay]| in_time_json(&in_time(days, numbers.redraws));
        found[WITH_THE_BEND] = bent(&chosen.days);
        beside[WITH_THE_BEND] = bent(&alike.days);
        said[WITH_THE_BEND] = found[WITH_THE_BEND]["answer"].clone();
        said["every_day_alike"][WITH_THE_BEND] = beside[WITH_THE_BEND]["answer"].clone();
    }
    add(&mut report, found);
    report.insert("clocks".to_string(), clocks);
    report.insert("every_day_alike".to_string(), beside);
    write_json(&folder.path().join("time.json"), &report).map_err(unwritten)?;
    write(&folder, "time.csv", &decay_csv(&chosen.days))?;
    let beside = decay_csv(&alike.days);
    write(&folder, "time_every_day_alike.csv", &beside)?;
    let done = folder.finish().map_err(unwritten)?;
    let mut all = Map::new();
    all.insert("out".to_string(), json!(done.display().to_string()));
    add(&mut all, said);
    all.insert("vm_hwm_kib".to_string(), json!(peak_rss_kib()));
    Ok((COMPLETE, Value::Object(all)))
}

fn proven(
    held: &Held<'_>,
    near: &[FreeDay],
    (numbers, bends, threads): (&Numbers, &Bends, usize),
) -> Proven {
    let tried = Tried::drifts_after(numbers, &Part::JUDGED_AFTER);
    let alone = made_in_passes((numbers, &NO_BENDS, threads), &tried, |tried| {
        let read = spread(threads, near, |day| {
            let judged = held.judged(day).ok()?;
            Some(day_times(&judged, numbers, tried))
        });
        read.into_iter().flatten().collect()
    });
    let alone_in = |year: i32, after, group| {
        let made = alone.iter().find(|times| times.year == year)?;
        made.at(after, group).map(|made| made.alone())
    };
    let read = spread(threads, near, |day| {
        let judged = held
            .judged(day)
            .map_err(|reason| (day.day().date, reason))?;
        let year = judged.day.date.year();
        let alone = |after, group| alone_in(year, after, group);
        let found = decay_of(&judged, alone, bends.growth(year, judged.day.days_left));
        Ok((found, evening(&judged), morning(&judged)))
    });
    let (mut days, mut evenings, mut mornings) = (Vec::new(), Vec::new(), Vec::new());
    let mut left_out = LeftOut::new();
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
    Proven {
        days,
        alone,
        left_out,
    }
}

fn against(clocks: &Value) -> Vec<Value> {
    let parts = clocks["parts"].as_array().into_iter().flatten();
    let told = parts.map(|part| {
        let named = ["days_left", "part", "strikes", "days_apart"];
        let kept = named.into_iter().chain(["against_every_day_alike"]);
        kept.map(|name| (name.to_string(), part[name].clone()))
            .collect::<Map<String, Value>>()
    });
    told.map(Value::Object).collect()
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
