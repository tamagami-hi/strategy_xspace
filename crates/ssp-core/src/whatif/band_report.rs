use crate::whatif::paths_report::clock;
use crate::whatif::straddle_band::{BandSeen, LAST_DAYS, LastDays, TOO_FEW_INSIDE, is_inside};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

struct Counted {
    date: Date,
    days_left: usize,
    inside: bool,
}

struct ADay<'a> {
    of: &'a Counted,
    before: LastDays,
}

fn one_season(counted: &[Counted]) -> Vec<ADay<'_>> {
    let inside: Vec<bool> = counted.iter().map(|day| day.inside).collect();
    let days = counted.iter().enumerate();
    days.map(|(at, of)| ADay {
        of,
        before: LastDays::of(&inside[..at]),
    })
    .collect()
}

fn told(days: &[ADay<'_>]) -> Value {
    let with_20 = days.iter().filter(|day| day.before.counted == LAST_DAYS);
    let warned = days.iter().filter(|day| day.before.warns());
    json!({
        "days": days.len(),
        "inside": days.iter().filter(|day| day.of.inside).count(),
        "days_after_the_first_20": with_20.count(),
        "the_line_stands_on": warned.count(),
    })
}

fn each(day: &ADay<'_>) -> Value {
    json!({
        "day": day.of.date.to_string(),
        "days_left": day.of.days_left,
        "inside": day.of.inside,
        "before": {"counted": day.before.counted, "inside": day.before.inside},
        "the_line_stands": day.before.warns(),
    })
}

pub fn band_json(seen: &[BandSeen]) -> Value {
    let mut left_out: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    let mut counted = Vec::with_capacity(seen.len());
    for day in seen {
        match day.found {
            Err(why) => left_out.entry(why).or_default().push(day.date.to_string()),
            Ok(stands) => counted.push(Counted {
                date: day.date,
                days_left: day.days_left,
                inside: is_inside(stands),
            }),
        }
    }
    counted.sort_by_key(|day| day.date);
    let years: BTreeSet<i32> = counted.iter().map(|day| day.date.year()).collect();
    let by_year = years.into_iter().map(|year| {
        let of = counted.partition_point(|day| day.date.year() < year);
        let until = counted.partition_point(|day| day.date.year() <= year);
        (year.to_string(), told(&one_season(&counted[of..until])))
    });
    let all = one_season(&counted);
    let from: BTreeSet<String> = seen.iter().map(|day| clock(day.from)).collect();
    json!({
        "judges": false,
        "asked_from": from,
        "last_days": LAST_DAYS,
        "the_line_stands_at_so_many_inside_or_fewer": TOO_FEW_INSIDE,
        "all_days_as_one_season": told(&all),
        "each_year_as_its_own_season": by_year.collect::<Map<String, Value>>(),
        "days": all.iter().map(each).collect::<Vec<Value>>(),
        "counted_nowhere": left_out,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/band_report.rs"]
mod tests;
