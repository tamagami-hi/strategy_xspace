use crate::whatif::ceiling::{
    A_GAIN, CeilingDay, Cell, EachLength, LENGTHS, Less, SHARED, Shifted, Taught, leanings, less,
    misses,
};
use crate::whatif::later::Later;
use crate::whatif::later_report::TOGETHER;
use serde_json::{Map, Value, json};
use time::Date;

const LAST_TWO: [(&str, usize); 2] = [("0", 0), ("1", 1)];
const AS_IT_IS: &str = "as_the_rule_has_it";
const KNOWING: &str = "at_the_real_forward";
const DECIDING: [&str; 3] = ["numbers", "shifts", "numbers_and_shifts"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Refit {
    by_the_other_years: usize,
    by_their_own: usize,
}

const ITS_OWN: Refit = Refit {
    by_the_other_years: 1,
    by_their_own: 2,
};
const OF_ALL: Refit = Refit {
    by_the_other_years: 3,
    by_their_own: 4,
};

fn name(cell: &Cell) -> String {
    let options = if cell.is_a_put { "puts" } else { "calls" };
    let (away, way) = (cell.distance.name(), cell.way.name());
    format!("{options} {away} after a {way} at {}", cell.after.name())
}

fn told(by_the_other_years: Less, by_their_own: Less) -> Value {
    let at = |length: usize| {
        json!({
            "by_the_other_years": by_the_other_years.each[length],
            "on_themselves": by_their_own.each[length],
        })
    };
    let each = LENGTHS.iter().enumerate();
    let mut told: Map<String, Value> = each
        .map(|(length, after)| (after.name().to_string(), at(length)))
        .collect();
    let added = json!({
        "by_the_other_years": by_the_other_years.together,
        "range": by_the_other_years.range,
        "a_hundredth_less_in_redraws": by_the_other_years.in_redraws,
        "on_themselves": by_their_own.together,
    });
    told.insert("the_three_added".to_string(), added);
    Value::Object(told)
}

fn gains(days: &[&CeilingDay], refit: Option<Refit>) -> Value {
    let dates: Vec<Date> = days.iter().map(|day| day.date).collect();
    let none = (Shifted::Not, Taught::ByTheirOwn);
    let old = misses(days, SHARED, none);
    let gain = |new: Vec<EachLength>| less(&dates, &old, &new);
    let both = |[others, own]: [usize; 2], shifted: Shifted| {
        told(
            gain(misses(days, others, (shifted, Taught::ByTheOtherYears))),
            gain(misses(days, own, (shifted, Taught::ByTheirOwn))),
        )
    };
    let as_it_is = [SHARED; 2];
    let mut found = Map::new();
    let mut tell = |name: &str, value: Value| found.insert(name.to_string(), value);
    if let Some(refit) = refit {
        let refit = [refit.by_the_other_years, refit.by_their_own];
        tell("numbers", both(refit, Shifted::Not));
        tell("numbers_and_shifts", both(refit, Shifted::ByCell));
    }
    tell("shifts", both(as_it_is, Shifted::ByCell));
    tell("shifts_by_the_hour", both(as_it_is, Shifted::ByCellAndHour));
    let each = leanings(days, SHARED).into_iter().map(|leaning| {
        json!({
            "cell": name(&leaning.cell),
            "days": leaning.days,
            "shift": leaning.shift,
            "inside": leaning.is_inside,
        })
    });
    tell("each_shift_on_themselves", each.collect());
    Value::Object(found)
}

pub fn ceiling_json(as_it_is: &[CeilingDay], knowing: &[CeilingDay]) -> Value {
    let later = Later::ALL.map(|group| (group.name(), Some(ITS_OWN)));
    let last_two = LAST_TWO.map(|(name, _)| (name, None));
    let is_its = |name: &str, day: &CeilingDay| match Later::of(day.days_left) {
        Some(group) => name == TOGETHER || name == group.name(),
        None => LAST_TWO.contains(&(name, day.days_left)),
    };
    let mut groups = Map::new();
    let mut worth_it = Vec::new();
    for (name, refit) in last_two
        .into_iter()
        .chain(later)
        .chain([(TOGETHER, Some(OF_ALL))])
    {
        let of = |days: &[CeilingDay]| {
            let days: Vec<&CeilingDay> = days.iter().filter(|day| is_its(name, day)).collect();
            (days.len(), gains(&days, refit))
        };
        let ((days, plain), (_, known)) = (of(as_it_is), of(knowing));
        for part in DECIDING.into_iter().filter(|_| refit.is_some()) {
            let gain = &known[part]["the_three_added"];
            let least = [&gain["by_the_other_years"], &gain["range"][0]];
            let [less, low] = least.map(|value| value.as_f64().unwrap_or(f64::NAN));
            if less >= A_GAIN && low > 0.0 {
                worth_it.push(json!({"days_left": name, "by": part, "misses_less_by": less}));
            }
        }
        let told = json!({
            "days": days,
            AS_IT_IS: plain,
            KNOWING: known,
        });
        groups.insert(name.to_string(), told);
    }
    json!({
        "asked_for": A_GAIN,
        "a_search_is_built": !worth_it.is_empty(),
        "because_of": worth_it,
        "groups": groups,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/ceiling_report.rs"]
mod tests;
