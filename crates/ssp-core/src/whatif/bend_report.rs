use crate::whatif::bends::{BendsOfDay, Slice, tried};
use crate::whatif::bends_made::{ASKED_FOR, AT_LEAST, MadeBend, YearsBend, answer};
use crate::whatif::judge::{Missed, add_missed};
use crate::whatif::memory::Memory;
use serde_json::{Map, Value, json};
use std::fmt::Write;

const ABOUT: &str = "the number says how fast the bend of the smile grows as the time left runs out: \
    time left now over time left later, to the power of the number; 0 is the rule as it is. It is \
    made from the shapes of two smiles of one day, each in its own height, so neither the drift \
    nor the answer to a move enters. The row every_pair is the number; the others are shown apart \
    and judge nothing, and over_the_night is in no other row";

pub fn bend_json(days: &[BendsOfDay], years: &[YearsBend]) -> Value {
    let mut missed = Missed::new();
    for day in days {
        add_missed(&mut missed, &day.missed);
    }
    json!({
        "about": ABOUT,
        "asked": {
            "years": ASKED_FOR,
            "at_least_in_one": AT_LEAST,
            "answer": answer(years).name(),
        },
        "years": years.iter().map(year).collect::<Vec<Value>>(),
        "missed": missed,
    })
}

fn year(held: &YearsBend) -> Value {
    let sums = held.sums.iter().map(|(memory, sum)| (*memory, json!(sum)));
    let each = held.with_each.iter();
    json!({
        "year": held.year,
        "number": held.number(),
        "memory": held.memory.name(),
        "days_scored": held.days_scored,
        "sums_of_daily_errors": named(sums),
        "with_each_memory": named(each.map(|(memory, number)| (*memory, json!(number)))),
        "rows": held.slices.iter().map(row).collect::<Vec<Value>>(),
    })
}

fn named(held: impl Iterator<Item = (Memory, Value)>) -> Map<String, Value> {
    held.map(|(memory, value)| (memory.name(), value)).collect()
}

fn row((slice, made): &(Slice, MadeBend)) -> Value {
    json!({
        "of": slice.name(),
        "number": made.number,
        "range": made.range,
        "days": made.days,
        "inside": made.inside,
        "shape_missed_less_by": made.missed_less_by,
    })
}

pub fn bend_csv(days: &[BendsOfDay]) -> String {
    let mut text =
        String::from("date,days_left,of,best_number,missed_with_0,missed_with_the_best\n");
    let tried = tried();
    let nothing = tried.partition_point(|number| *number < -1e-9);
    for day in days {
        for slice in Slice::ALL {
            let Some(errors) = day.errors(slice) else {
                continue;
            };
            let Some(best) = (0..errors.len()).min_by(|a, b| errors[*a].total_cmp(&errors[*b]))
            else {
                continue;
            };
            let written = writeln!(
                text,
                "{},{},{},{:.2},{:.6},{:.6}",
                day.date,
                day.days_left,
                slice.name(),
                tried[best],
                errors[nothing],
                errors[best],
            );
            debug_assert!(written.is_ok());
        }
    }
    text
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/bend_report.rs"]
mod tests;
