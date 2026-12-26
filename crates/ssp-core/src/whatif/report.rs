use crate::archive::chain::header::IST;
use crate::whatif::alone::drifts;
use crate::whatif::choose::Choice;
use crate::whatif::dials_report::{
    ABOUT_DRIFTS_AT_THE_EDGE, ABOUT_TIMES_AT_THE_EDGE, dials, drifts_at_the_edge, remembering,
    times_at_the_edge,
};
use crate::whatif::errors::{DayErrors, Distance, Hour, Row};
use crate::whatif::fast::{FAST, FASTER};
use crate::whatif::form::{After, Form, Group, Way};
use crate::whatif::judge::{Missed, add_missed};
use crate::whatif::make::median;
use crate::whatif::marks::Mark;
use crate::whatif::measure::{Examined, LeftOut, Measured};
use crate::whatif::nights::nights_json;
use crate::whatif::numbers::Numbers;
use crate::whatif::own::own_json;
use crate::whatif::rules::TIMES;
use crate::whatif::versions::Version;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use time::{Date, OffsetDateTime};

pub type Events = [(Date, String)];
type Largest = (Date, usize, [f64; Way::ALL.len()]);

const SIMPLE_NAMES: [&str; 2] = ["m", "k"];
const CHOSEN: [&str; 1] = ["rule"];
const ABOUT_TIME_AND_DRIFT: &str = "the time dial and the drift mean something only together: each \
    takes over a part of what the other could say, so neither is a finding by itself, not even \
    where one of them is 0 or 1";

pub fn measured_json(measured: &Measured, events: &Events) -> Value {
    let looked = measured.looked.iter();
    let largest = looked.map(|day| (day.date, day.days_left, day.largest));
    let gaps = measured.looked.iter().filter_map(|day| day.forward_gap);
    let kept = &measured.kept;
    let tested: BTreeSet<Date> = kept.errors.iter().map(|day| day.date).collect();
    let making = measured.looked.iter();
    let making = making.filter(|day| !tested.contains(&day.date));
    json!({
        "days": {
            "judged": measured.looked.len(),
            "tested": kept.errors.len(),
            "first": measured.looked.first().map(|day| day.date.to_string()),
            "last": measured.looked.last().map(|day| day.date.to_string()),
        },
        "left_out": reasons(&measured.left_out),
        "dials_of": kept.dials.name(),
        "numbers": searched(&kept.numbers),
        "dials": dials(&kept.years),
        "about_time_and_drift": ABOUT_TIME_AND_DRIFT,
        "drifts_at_the_edge": drifts_at_the_edge(&kept.years),
        "about_drifts_at_the_edge": ABOUT_DRIFTS_AT_THE_EDGE,
        "times_at_the_edge": times_at_the_edge(&kept.years),
        "about_times_at_the_edge": ABOUT_TIMES_AT_THE_EDGE,
        "choice": kept.choice.as_ref().map(chosen),
        "marks": marked(&kept.marks),
        "test_years_without_a_rule": measured.untested_years,
        "errors": errors(&kept.errors, &names_of_forms(), events),
        "beside": beside(&measured.beside, events),
        "dials_memory": remembering(&measured.remembering),
        "fast_days": fast_days(largest.collect()),
        "forward_gap": spread_of(gaps.collect()),
        "missed": missed(kept.errors.iter().map(|day| &day.missed)),
        "missed_on_days_that_only_make_dials": missed(making.map(|day| &day.missed)),
        "own": own_json(&measured.own),
        "own_missed": missed(measured.own.iter().map(|day| &day.missed)),
        "nights": nights_json(&measured.nights, &kept.numbers),
        "nights_left_out": reasons(&measured.nights_left_out),
    })
}

fn names_of_forms() -> Vec<&'static str> {
    Form::all().map(Form::name).collect()
}

fn chosen(choice: &Choice) -> Value {
    let tried = choice.tried.iter().map(|tried| {
        json!({
            "form": tried.form.name(),
            "sum_of_daily_errors": tried.total,
            "better_in_redraws": tried.kept,
        })
    });
    json!({
        "form": choice.form.name(),
        "days": choice.days,
        "tried": tried.collect::<Vec<Value>>(),
    })
}

fn beside(version: &Version, events: &Events) -> Value {
    json!({
        "dials_of": version.dials.name(),
        "numbers": searched(&version.numbers),
        "dials": dials(&version.years),
        "choice": version.choice.as_ref().map(chosen),
        "marks": marked(&version.marks),
        "errors": errors(&version.errors, &names_of_forms(), events),
    })
}

pub fn examined_json(examined: &Examined, events: &Events) -> Value {
    let judged = examined.errors.iter();
    let largest = judged.map(|day| (day.date, day.days_left, day.largest));
    json!({
        "days": {
            "judged": examined.errors.len(),
            "first": examined.errors.first().map(|day| day.date.to_string()),
            "last": examined.errors.last().map(|day| day.date.to_string()),
        },
        "left_out": reasons(&examined.left_out),
        "marks": marked(&examined.marks),
        "errors": errors(&examined.errors, &CHOSEN, events),
        "fast_days": fast_days(largest.collect()),
        "missed": missed(examined.errors.iter().map(|day| &day.missed)),
    })
}

fn searched(numbers: &Numbers) -> Value {
    let span = |values: &[f64]| json!([values.first(), values.last(), values.len()]);
    json!({
        "start_every_seconds": numbers.start_every,
        "least_days": numbers.least_days,
        "least_days_for_two": numbers.least_days_for_two,
        "least_days_to_remember": numbers.least_days_to_remember,
        "time_dial_from_to_values": span(&TIMES),
        "drift_from_to_values": span(&drifts(numbers)),
        "redraws": numbers.redraws,
        "dial_from_to_values": span(&numbers.nodes),
        "level_from_to_values": span(&numbers.levels),
        "growth_from_to_values": span(&numbers.growths),
    })
}

pub fn reasons(left_out: &LeftOut) -> Vec<Value> {
    let mut held: BTreeMap<&str, Vec<Date>> = BTreeMap::new();
    for (date, reason) in left_out {
        held.entry(reason).or_default().push(*date);
    }
    let named = held.into_iter().map(|(reason, mut dates)| {
        dates.sort();
        json!({
            "reason": reason,
            "days": dates.len(),
            "first": dates.first().map(Date::to_string),
            "last": dates.last().map(Date::to_string),
            "dates": dates.iter().map(Date::to_string).collect::<Vec<String>>(),
        })
    });
    named.collect()
}

pub(super) fn marked(marks: &[Mark]) -> Value {
    if marks.is_empty() {
        return Value::Null;
    }
    json!({
        "all_passed": marks.iter().all(|mark| mark.passed),
        "each": marks,
    })
}

struct Table<'a> {
    names: Vec<&'a str>,
    rows: Vec<Value>,
}

impl Table<'_> {
    fn add(&mut self, by: &str, of: &str, after: After, days: &[(u32, Vec<f64>)]) {
        if days.is_empty() {
            return;
        }
        let mut row = Map::new();
        row.insert("by".to_string(), json!(by));
        row.insert("of".to_string(), json!(of));
        row.insert("after".to_string(), json!(after.name()));
        row.insert("days".to_string(), json!(days.len()));
        let options: u64 = days.iter().map(|(options, _)| u64::from(*options)).sum();
        row.insert("options".to_string(), json!(options));
        for (at, name) in self.names.iter().enumerate() {
            let sum: f64 = days.iter().map(|(_, errors)| errors[at]).sum();
            row.insert((*name).to_string(), json!(sum / days.len() as f64));
        }
        self.rows.push(Value::Object(row));
    }
}

fn day_mean(day: &DayErrors, wanted: impl Fn(&Row) -> bool) -> Option<(u32, Vec<f64>)> {
    let options = day.rows.iter().filter(|row| wanted(row));
    let options = options.map(|row| row.options).sum();
    Some((options, day.means(&wanted)?))
}

pub(super) fn errors(days: &[DayErrors], rules: &[&str], events: &Events) -> Vec<Value> {
    let mut table = Table {
        names: SIMPLE_NAMES.iter().chain(rules).copied().collect(),
        rows: Vec::new(),
    };
    let years: BTreeSet<i32> = days.iter().map(|day| day.date.year()).collect();
    let kinds: BTreeSet<&String> = events.iter().map(|(_, kind)| kind).collect();
    for after in After::ALL {
        let means = |day_wanted: &dyn Fn(&DayErrors) -> bool, wanted: &dyn Fn(&Row) -> bool| {
            let held = days.iter().filter(|day| day_wanted(day));
            held.filter_map(|day| day_mean(day, |row| row.key.after == after && wanted(row)))
                .collect::<Vec<(u32, Vec<f64>)>>()
        };
        let every = |_: &DayErrors| true;
        let marked = |row: &Row| row.key.group.is_marked() && row.is_judged();
        table.add("all", "0_or_1_day_left", after, &means(&every, &marked));
        for year in &years {
            let in_year = |day: &DayErrors| day.date.year() == *year;
            table.add("year", &year.to_string(), after, &means(&in_year, &marked));
        }
        for group in Group::ALL {
            let held = means(&every, &|row| row.key.group == group && row.is_judged());
            table.add("group", group.name(), after, &held);
        }
        for way in Way::ALL {
            let held = means(&every, &|row| row.key.way == way && marked(row));
            table.add("side", way.name(), after, &held);
        }
        for hour in Hour::ALL {
            let held = means(&every, &|row| row.hour == hour && marked(row));
            table.add("hour", hour.name(), after, &held);
        }
        for distance in Distance::JUDGED.into_iter().chain([Distance::Beyond]) {
            let held = means(&every, &|row| {
                row.distance == distance && row.key.group.is_marked()
            });
            table.add("distance", distance.name(), after, &held);
        }
        for (of, settled) in [("settled", true), ("alive", false)] {
            let held = means(&every, &|row| row.settled == settled && marked(row));
            table.add("option", of, after, &held);
        }
        for kind in &kinds {
            let on = |day: &DayErrors| events.contains(&(day.date, (*kind).clone()));
            table.add("event", kind, after, &means(&on, &marked));
        }
        for way in Way::ALL {
            let marked = days.iter().filter(|day| day.days_left <= 1);
            let held = marked.flat_map(|day| &day.fast);
            let held = held.filter(|fast| fast.after == after && fast.way == way);
            let means = held.map(|fast| {
                let options = f64::from(fast.options);
                let means = fast.errors.iter().map(|error| error / options);
                (fast.options, means.collect())
            });
            table.add("fast", way.name(), after, &means.collect::<Vec<_>>());
        }
    }
    table.rows
}

fn fast_days(days: Vec<Largest>) -> Vec<Value> {
    let mut years: BTreeMap<i32, [[u64; 2]; 2]> = BTreeMap::new();
    for (date, _, largest) in days.into_iter().filter(|(_, left, _)| *left <= 1) {
        let counts = years.entry(date.year()).or_default();
        for (largest, counts) in largest.into_iter().zip(counts) {
            for (least, count) in [FAST, FASTER].into_iter().zip(counts) {
                *count += u64::from(largest >= least);
            }
        }
    }
    let rows = years.into_iter().map(|(year, [falls, rises])| {
        json!({
            "year": year,
            "falls": falls[0],
            "falls_of_1_percent": falls[1],
            "rises": rises[0],
            "rises_of_1_percent": rises[1],
        })
    });
    rows.collect()
}

fn spread_of(mut values: Vec<f64>) -> Value {
    values.sort_by(f64::total_cmp);
    let days = values.len();
    json!({
        "days": days,
        "middle_day": median(values.clone()),
        "95_of_100_days_below": values.get(days * 95 / 100),
        "largest": values.last(),
    })
}

fn missed<'a>(days: impl Iterator<Item = &'a Missed>) -> Missed {
    let mut held = Missed::new();
    for missed in days {
        add_missed(&mut held, missed);
    }
    held
}

pub fn days_csv(days: &[DayErrors], rules: &[&str]) -> String {
    let names: Vec<&str> = SIMPLE_NAMES.iter().chain(rules).copied().collect();
    let mut text = format!(
        "date,days_left,side,after,start,options,{}\n",
        names.join(",")
    );
    for day in days {
        for after in After::ALL {
            for way in Way::ALL {
                let wanted =
                    |row: &Row| row.key.after == after && row.key.way == way && row.is_judged();
                if let Some((options, means)) = day_mean(day, wanted) {
                    line(&mut text, day, (way.name(), after, ""), options, &means);
                }
            }
            for fast in day.fast.iter().filter(|fast| fast.after == after) {
                let side = match fast.way {
                    Way::Fall => "fast_fall",
                    Way::Rise => "fast_rise",
                };
                let options = f64::from(fast.options);
                let means: Vec<f64> = fast.errors.iter().map(|error| error / options).collect();
                let of = (side, after, &*time_of(fast.start));
                line(&mut text, day, of, fast.options, &means);
            }
        }
    }
    text
}

pub fn gaps_csv(days: &[DayErrors]) -> String {
    let mut text = String::from(
        "date,days_left,forward_less_index_at_09_20,forward_less_index_at_the_close\n",
    );
    for day in days {
        let [start, close] = day.gaps.map(|gap| match gap {
            Some(gap) => format!("{gap:.4}"),
            None => String::new(),
        });
        let written = writeln!(text, "{},{},{start},{close}", day.date, day.days_left);
        debug_assert!(written.is_ok());
    }
    text
}

fn line(
    text: &mut String,
    day: &DayErrors,
    (side, after, start): (&str, After, &str),
    options: u32,
    means: &[f64],
) {
    let errors: Vec<String> = means.iter().map(|mean| format!("{mean:.6}")).collect();
    let (date, left, after) = (day.date, day.days_left, after.name());
    let errors = errors.join(",");
    let written = writeln!(
        text,
        "{date},{left},{side},{after},{start},{options},{errors}"
    );
    debug_assert!(written.is_ok());
}

pub(super) fn time_of(second: u64) -> String {
    let at = i64::try_from(second)
        .ok()
        .and_then(|second| OffsetDateTime::from_unix_timestamp(second).ok());
    at.map_or_else(String::new, |at| {
        let at = at.to_offset(IST);
        format!("{:02}:{:02}", at.hour(), at.minute())
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/report.rs"]
mod tests;
