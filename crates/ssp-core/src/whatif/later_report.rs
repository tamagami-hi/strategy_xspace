use crate::whatif::by_week::ByWeek;
use crate::whatif::days::TradingDays;
use crate::whatif::dials_report::dials;
use crate::whatif::errors::{DayErrors, Distance, SIMPLE};
use crate::whatif::form::{After, Form, Group, Key, Way};
use crate::whatif::grown::{Grown, gains};
use crate::whatif::growth::PLACES;
use crate::whatif::later::{
    Bending, EACH_ITS_OWN, ITS_OWN, Later, LaterDay, ONE_LINE, Place, SHARED, Sums, TOLD,
    over_the_night,
};
use crate::whatif::later_cells::{by_the_hour_before, one_way, year_by_year};
use crate::whatif::later_forward::gains_json;
use crate::whatif::later_usual::{YearsLines, lines_json};
use crate::whatif::limits::Limits;
use crate::whatif::make::YearRule;
use crate::whatif::nights::Morning;
use crate::whatif::redraw::{SEED, drawn, middle_90, share_above_zero};
use crate::whatif::report::{errors, marked};
use crate::whatif::right_rule::{Told, marks_told};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const TOGETHER: &str = "2_or_more";
const NAMES: [&str; TOLD] = ["m", "k", "shared", "its_own", "one_line", "each_its_own"];
pub(super) const RULES: [&str; TOLD - SIMPLE] = ["shared", "its_own", "one_line", "each_its_own"];
const LESS: [(&str, usize, usize); 4] = [
    ("its_own_than_the_shared", SHARED, ITS_OWN),
    ("one_line_than_the_shared", SHARED, ONE_LINE),
    ("one_line_than_its_own", ITS_OWN, ONE_LINE),
    ("each_its_own_than_one_line", ONE_LINE, EACH_ITS_OWN),
];
const JUDGED_AFTER: [After; 3] = [After::Sixty, After::Long, After::Close];
const A_HUNDREDTH_LESS: f64 = 0.99;
const FAIR_TO_JUDGE_ALONE: f64 = 0.95;
const ONE_DAY_LEFT: &str = "1";

type Its = BTreeMap<Later, Vec<YearRule>>;

pub struct Found<'a> {
    pub form: Form,
    pub made: [&'a Its; RULES.len() - 1],
    pub lines: &'a [YearsLines],
    pub days: &'a [LaterDay],
    pub last_two: &'a [LaterDay],
    pub at_the_real_forward: &'a [LaterDay],
    pub bending: &'a [Bending],
    pub trading: &'a TradingDays,
}

pub(super) fn of_day(day: &LaterDay, wanted: impl Fn(&Place) -> bool) -> Option<Sums> {
    let mut sums = Sums::default();
    let held = day.cells.iter().filter(|(place, _)| wanted(place));
    held.for_each(|(_, held)| sums.add(held));
    (sums.options > 0).then_some(sums)
}

fn is_far(distance: Distance) -> bool {
    distance == Distance::Far
}

fn missed(days: &[&LaterDay], redraws: usize) -> Vec<Value> {
    let mut rows = Vec::new();
    for after in After::ALL {
        for (side, way) in [
            ("both", None),
            ("fall", Some(Way::Fall)),
            ("rise", Some(Way::Rise)),
        ] {
            for (away, far) in [
                ("all", None),
                ("below_1_percent", Some(false)),
                ("1_to_3_percent", Some(true)),
            ] {
                let wanted = |place: &Place| {
                    let sided = way.is_none_or(|way| place.way == way);
                    let away = far.is_none_or(|far| is_far(place.distance) == far);
                    place.after == after && sided && away
                };
                let held: Vec<Sums> = days.iter().filter_map(|day| of_day(day, wanted)).collect();
                if held.is_empty() {
                    continue;
                }
                let mean = |of: &dyn Fn(&Sums) -> f64| {
                    let each = held.iter().map(|day| of(day) / f64::from(day.options));
                    each.sum::<f64>() / held.len() as f64
                };
                let time_value = mean(&|day| day.time_value);
                let rupees: [f64; TOLD] = std::array::from_fn(|rule| mean(&|day| day.missed[rule]));
                let less = |(name, old, new): (&str, usize, usize)| {
                    let gains = held
                        .iter()
                        .map(|day| (day.missed[old] - day.missed[new]) / f64::from(day.options));
                    let seed = SEED ^ rows.len() as u64;
                    let gains: Vec<f64> = gains.collect();
                    let told = json!({
                        "by": 1.0 - rupees[new] / rupees[old],
                        "in_redraws": share_above_zero(&gains, redraws, seed),
                    });
                    (name.to_string(), told)
                };
                let less: Map<String, Value> = LESS.into_iter().map(less).collect();
                let named = |of: &dyn Fn(f64) -> f64| -> Map<String, Value> {
                    let each = NAMES.iter().zip(rupees);
                    each.map(|(name, rupees)| (name.to_string(), json!(of(rupees))))
                        .collect()
                };
                rows.push(json!({
                    "after": after.name(),
                    "side": side,
                    "distance": away,
                    "days": held.len(),
                    "options": held.iter().map(|day| u64::from(day.options)).sum::<u64>(),
                    "time_value": time_value,
                    "missed": named(&|rupees| rupees),
                    "missed_of_the_time_value": named(&|rupees| rupees / time_value),
                    "misses_less": less,
                }));
            }
        }
    }
    rows
}

fn told(told: &Told) -> Value {
    let mut held = marked(&told.marks);
    held["a_right_rule_holds_them_in"] = json!(told.a_right_rule_holds_them);
    held
}

fn gained(days: &[&Grown], redraws: usize) -> Value {
    let found = gains(days.iter().map(|day| (1.0, *day)));
    let mut again: Vec<Vec<f64>> = vec![Vec::new(); PLACES.len()];
    drawn(days.len(), redraws, SEED, |counts| {
        let days = days.iter().zip(counts);
        let found = gains(days.map(|(day, count)| (f64::from(*count), *day)));
        for (again, found) in again.iter_mut().zip(found) {
            again.extend(found);
        }
    });
    json!({
        "days": days.len(),
        "gains": found,
        "ranges": again.into_iter().map(middle_90).collect::<Vec<_>>(),
    })
}

fn bends(found: &Found<'_>, redraws: usize) -> Value {
    let mornings: Vec<Morning> = found
        .bending
        .iter()
        .filter_map(|day| day.morning.clone())
        .collect();
    let name = |days_left: usize| match days_left {
        0 => None,
        1 => Some(ONE_DAY_LEFT),
        _ => Later::of(days_left).map(Later::name),
    };
    let mut rows = Vec::new();
    for asked in [ONE_DAY_LEFT]
        .into_iter()
        .chain(Later::ALL.map(Later::name))
    {
        let days = found.bending.iter();
        let days: Vec<&Bending> = days
            .filter(|day| name(day.days_left) == Some(asked))
            .collect();
        let by_day: Vec<&Grown> = days.iter().map(|day| &day.by_day).collect();
        let nights = days.iter().filter_map(|day| {
            let evening = day.evening.as_ref()?;
            over_the_night(evening, evening.next(&mornings, found.trading)?)
        });
        let nights: Vec<_> = nights.collect();
        let grown: Vec<&Grown> = nights.iter().map(|night| &night.grown).collect();
        let bends: Vec<[f64; 2]> = nights.iter().filter_map(|night| night.bends).collect();
        let mean = |of: &dyn Fn(&[f64; 2]) -> f64| {
            (!bends.is_empty()).then(|| bends.iter().map(of).sum::<f64>() / bends.len() as f64)
        };
        let gone = nights.iter().map(|night| night.gone).sum::<f64>() / nights.len() as f64;
        let mut over = gained(&grown, redraws);
        over["log_of_the_time_gone"] = json!(gone);
        over["one_move_away"] = json!({
            "nights": bends.len(),
            "evening": mean(&|bends| bends[0]),
            "morning": mean(&|bends| bends[1]),
        });
        rows.push(json!({
            "days_left": asked,
            "by_day": gained(&by_day, redraws),
            "over_the_night": over,
        }));
    }
    json!({"places": PLACES, "each": rows})
}

fn lacking(form: Form, made: &[YearRule], days: &[&LaterDay]) -> Vec<Value> {
    let years: BTreeSet<i32> = days.iter().map(|day| day.errors.date.year()).collect();
    let keys = || Key::all().filter(|key| key.group == Group::More);
    let of = |year: i32| {
        let rule = made.iter().find(|rule| rule.year == year);
        let held = move |key: &Key| rule.is_some_and(|rule| rule.at(form, *key).is_some());
        let lacks = keys().filter(move |key| !held(key));
        lacks
            .map(move |key| json!({"year": year, "after": key.after.name(), "way": key.way.name()}))
    };
    years.into_iter().flat_map(of).collect()
}

fn second_line(days: &[LaterDay]) -> Value {
    let of = |rule: usize| -> Vec<f64> {
        let missed = |day: &LaterDay| {
            let each = JUDGED_AFTER.into_iter();
            let each = each.filter_map(|after| of_day(day, |place| place.after == after));
            let each = each.map(|sums| sums.missed[rule] / f64::from(sums.options));
            each.sum::<f64>()
        };
        days.iter().map(missed).collect()
    };
    let (one, each) = (of(ONE_LINE), of(EACH_ITS_OWN));
    let weeks = ByWeek::of(days.iter().map(|day| day.errors.date));
    let again = weeks.redrawn([&one, &each]);
    let less = again
        .iter()
        .filter(|[one, each]| *each <= A_HUNDREDTH_LESS * one);
    let share = less.count() as f64 / again.len() as f64;
    let sum = |days: &[f64]| days.iter().sum::<f64>();
    json!({
        "misses_less_by": 1.0 - sum(&each) / sum(&one),
        "a_hundredth_less_in_redraws": share,
        "takes_the_place_of_the_first": share >= FAIR_TO_JUDGE_ALONE,
    })
}

pub fn later_json(found: &Found<'_>, limits: &Limits, redraws: usize) -> Value {
    let mut groups = Map::new();
    let mut alone = true;
    let mut right = Map::new();
    let each = Later::ALL.map(|group| (group.name(), Some(group)));
    for (at, (name, group)) in each.into_iter().chain([(TOGETHER, None)]).enumerate() {
        let is_its = |day: &&LaterDay| {
            group.is_none_or(|group| Later::of(day.errors.days_left) == Some(group))
        };
        let days: Vec<&LaterDay> = found.days.iter().filter(is_its).collect();
        let later = found.at_the_real_forward.iter();
        let later = later.filter(|day| Later::of(day.errors.days_left).is_some());
        let knowing: Vec<&LaterDay> = later.filter(is_its).collect();
        let judged: Vec<DayErrors> = days.iter().map(|day| day.errors.clone()).collect();
        let marks = [SHARED, ITS_OWN, ONE_LINE, EACH_ITS_OWN]
            .map(|rule| marks_told(&judged, rule, limits, (redraws, at as u64)));
        let share = marks[0].a_right_rule_holds_them;
        alone &= group.is_none() || share.is_some_and(|share| share >= FAIR_TO_JUDGE_ALONE);
        right.insert(name.to_string(), json!(share));
        let marks = RULES.iter().zip(&marks);
        let marks: Map<String, Value> = marks
            .map(|(rule, marks)| (rule.to_string(), told(marks)))
            .collect();
        let numbers = |group: Later| -> Map<String, Value> {
            let made = RULES[1..].iter().zip(found.made);
            let of = |(rule, made): (&&str, &Its)| {
                let mut numbers = dials(&made[&group]);
                numbers.retain(|row| row["form"] == found.form.name() && row["group"] == TOGETHER);
                (rule.to_string(), Value::Array(numbers))
            };
            made.map(of).collect()
        };
        let lacks = group.map(|group| lacking(found.form, &found.made[0][&group], &days));
        groups.insert(
            name.to_string(),
            json!({
                "days": days.len(),
                "numbers": group.map(numbers),
                "shared_for_want_of_days": lacks,
                "missed": missed(&days, redraws),
                "marks_as_they_would_read": marks,
                "missed_in_one_direction": one_way(&days, RULES.len(), redraws),
                "at_the_real_forward": {
                    "missed": missed(&knowing, redraws),
                    "missed_in_one_direction": one_way(&knowing, RULES.len(), redraws),
                },
                "by_the_hour_before": by_the_hour_before(&days, RULES.len(), redraws),
            }),
        );
    }
    let mut before = Map::new();
    let mut one_direction = Map::new();
    let last_two = [0, 1].map(|days_left: usize| {
        let [days, knowing] = [found.last_two, found.at_the_real_forward].map(|days| {
            let days = days.iter().filter(|day| day.errors.days_left == days_left);
            days.collect::<Vec<&LaterDay>>()
        });
        let name = days_left.to_string();
        let told = json!({
            "as_the_rule_has_it": one_way(&days, 1, redraws),
            "at_the_real_forward": one_way(&knowing, 1, redraws),
        });
        one_direction.insert(name.clone(), told);
        before.insert(name.clone(), by_the_hour_before(&days, 1, redraws));
        (name, year_by_year(&days, redraws))
    });
    let every_day: Vec<&LaterDay> = found.at_the_real_forward.iter().collect();
    let is_later = |day: &&LaterDay| Later::of(day.errors.days_left).is_some();
    let knowing = found.at_the_real_forward.iter().filter(is_later);
    let knowing: Vec<LaterDay> = knowing.cloned().collect();
    let every: Vec<DayErrors> = found.days.iter().map(|day| day.errors.clone()).collect();
    let mut control = errors(&every, &RULES, &[]);
    control.retain(|row| row["by"] == "group");
    json!({
        "judges": false,
        "a_right_rule_holds_the_marks_in": right,
        "to_be_judged": if alone { "each_group_by_itself" } else { "2_or_more_together" },
        "groups": groups,
        "errors_as_the_rule_s_own_report_has_them": control,
        "the_last_two_days_by_year": last_two.into_iter().collect::<Map<String, Value>>(),
        "the_last_two_days_by_the_hour_before": before,
        "the_last_two_days_in_one_direction": one_direction,
        "the_forward_beyond_the_index_s_move": gains_json(&every_day, redraws),
        "the_bend": bends(found, redraws),
        "the_usual_smile": lines_json(found.lines),
        "the_second_line": second_line(found.days),
        "the_second_line_at_the_real_forward": second_line(&knowing),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/later_report.rs"]
pub(crate) mod tests;
