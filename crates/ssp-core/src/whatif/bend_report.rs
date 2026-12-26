use crate::whatif::bends::{BendsOfDay, Slice, tried};
use crate::whatif::bends_made::{ASKED_FOR, AT_LEAST, MadeBend, YearsBend, answer};
use crate::whatif::bends_mean::{ByTheMean, YearsMean};
use crate::whatif::growth::PLACES;
use crate::whatif::judge::{Missed, add_missed};
use crate::whatif::make::median;
use crate::whatif::memory::Memory;
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fmt::Write;

const ABOUT: &str = "the number says how fast the bend of the smile grows as the time left runs out: \
    time left now over time left later, to the power of the number; 0 is the rule as it is. It is \
    made from the shapes of two smiles of one day, each in its own height, so neither the drift \
    nor the answer to a move enters. The row every_pair is the number; the others are shown apart, \
    and over_the_night is in no other row. Prices of single strikes are noisy, and that noise pulls \
    every_pair down; with_the_noise_of_both_smiles_allowed_for does not follow it and comes out a \
    little high where the bend itself wanders, so the truth lies between the two. Dropped is said \
    only where both lie below the limit in all three years";
const ABOUT_THE_MEAN: &str = "the number with which the mean later bend is the mean of what the \
    form makes of the first one, each bend a part of its own height, over the pairs of all days of \
    the years before, a day counting once; the noise of a single smile falls out of both means, \
    so this number says how the bend grows and not what foretells one smile from another";
const ABOUT_THE_USUAL: &str = "the usual smile, from the days before: at each place, in usual moves \
    from the money, how far volatility lies above the height, as a part of it. gain: how much that \
    rises when the time left shrinks, in the logarithm of the time left, a straight line through \
    each day's own smiles against the day's own mean; level: where it stands with one usual day \
    left, for 0 and for 1 day left. The rule adds the usual smile later less the usual smile now, \
    and the money gives way so that the mean of both sides one usual move away stays";
const ABOUT_THE_SCATTER: &str = "how far one strike's volatility lies off the smooth line through \
    its neighbours, as a part of the height: each day's median over four strikes beside each other \
    on one side of the forward, then the median of the days";

pub fn bend_json(days: &[BendsOfDay], years: &[YearsBend], means: &[YearsMean]) -> Value {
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
        "about_the_mean": ABOUT_THE_MEAN,
        "about_the_usual": ABOUT_THE_USUAL,
        "by_the_mean": means.iter().map(of_the_mean).collect::<Vec<Value>>(),
        "years": years.iter().map(year).collect::<Vec<Value>>(),
        "about_scatter_of_a_strike": ABOUT_THE_SCATTER,
        "scatter_of_a_strike": scatters(days),
        "missed": missed,
    })
}

fn scatters(days: &[BendsOfDay]) -> Vec<Value> {
    let mut held: BTreeMap<(usize, Option<i32>), Vec<f64>> = BTreeMap::new();
    for day in days {
        for year in [None, Some(day.date.year())] {
            let of = held.entry((day.days_left, year)).or_default();
            of.extend(day.scatter);
        }
    }
    let rows = held.into_iter().map(|((days_left, year), scatters)| {
        json!({
            "days_left": days_left,
            "year": year,
            "days": scatters.len(),
            "median": median(scatters),
        })
    });
    rows.collect()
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

fn of_the_mean(held: &YearsMean) -> Value {
    let told = |made: &ByTheMean| {
        json!({
            "number": made.number,
            "range": made.range,
            "days": made.days,
            "inside": made.inside,
        })
    };
    let mut row = told(&held.both);
    row["year"] = json!(held.year);
    row["usual"] = json!(held.usual.as_ref().map(|usual| {
        let [today, one] = usual.growth;
        json!({
            "places": PLACES,
            "gain": today.gain,
            "ranges": usual.ranges,
            "days": usual.days,
            "level": [today.level, one.level],
        })
    }));
    for (left, gains) in held.gains_apart.iter().enumerate() {
        row[format!("gain_with_{left}_left")] = json!(gains);
    }
    for (left, made) in &held.by_days_left {
        row[format!("with_{left}_left")] = told(made);
    }
    row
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

pub fn bend_csv(days: &[BendsOfDay], finer: bool) -> String {
    let mut text = String::from(
        "date,days_left,scatter_of_a_strike,of,best_number,missed_with_0,missed_with_the_best\n",
    );
    let tried = tried(finer);
    let nothing = tried.partition_point(|number| *number < -1e-9);
    for day in days {
        let scatter = day.scatter.map(|scatter| format!("{scatter:.6}"));
        let scatter = scatter.unwrap_or_default();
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
                "{},{},{},{},{:.2},{:.6},{:.6}",
                day.date,
                day.days_left,
                scatter,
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
