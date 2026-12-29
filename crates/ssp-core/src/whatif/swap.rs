use crate::whatif::fades::{GAP, Stood};
use crate::whatif::gap_gains::{GapSeen, gaps_json};
use crate::whatif::judging::Start;
use crate::whatif::luck::Stands;
use crate::whatif::mark::{EDGE, FIVE_IN_100};
use crate::whatif::paths::{Swap, swapped};
use crate::whatif::played::PlayedDay;
use crate::whatif::priced_seen::{
    BOTH, ENDS, EXPIRY_DAY_CLOSES_BY, LEFT, MOST_DAYS_LEFT, PRICED, PricedSeen, Ticks, WENT,
    priced_on, ticks_seen,
};
use crate::whatif::smiles::small_all_day;
use crate::whatif::width::{WidthSeen, width_json};
use serde_json::{Map, Value, json};
use time::Date;

pub const READINGS: [&str; 5] = [
    "as_judged",
    "the_index_as_it_went",
    "volatility_as_the_rule_says",
    "both",
    "the_forward_s_gap_as_it_went",
];
const A_HALF: usize = 4;
const LAST_TRADES: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct SwapSeen {
    pub date: Date,
    pub days_left: usize,
    pub went: [Option<f64>; ENDS.len()],
    pub readings: [PricedSeen; READINGS.len()],
    pub last: [Option<Ticks>; PRICED.len()],
}

pub fn gap_as_it_went<D: PlayedDay>(start: &Start<'_, D>) -> Vec<f64> {
    let day = Stood::of(small_all_day(start.day, start.read.timed()).marks);
    let from = start.paths.from;
    let off = |minute: usize| day.off(minute, from)[GAP];
    let minutes = 0..start.paths.minutes();
    minutes.map(|at| off(from + at) - off(from)).collect()
}

pub(super) fn went(real: &[f32]) -> [Option<f64>; ENDS.len()] {
    ENDS.map(|(_, minutes)| {
        let level = |at: usize| real.get(at).copied().map(f64::from);
        let moved = level(minutes.unwrap_or(real.len() - 1))? - level(0)?;
        moved.is_finite().then_some(moved)
    })
}

pub fn swap_seen<D: PlayedDay>(start: &Start<'_, D>) -> Option<SwapSeen> {
    let days_left = start.known.day().days_left;
    if days_left > MOST_DAYS_LEFT {
        return None;
    }
    let real = start.way.column().path(0);
    let of = |index: bool, by_the_rule: bool| {
        let swap = Swap {
            index: index.then_some(&real[..]),
            by_the_rule,
            ..Swap::default()
        };
        let around = (start.known, start.behind, start.dialled);
        let paths = swapped(around, start.paths, swap).ok()?;
        priced_on(start, &paths).ok()
    };
    Some(SwapSeen {
        date: start.known.date(),
        days_left,
        went: went(&real),
        readings: [
            priced_on(start, start.paths).ok()?,
            of(true, false)?,
            of(false, true)?,
            of(true, true)?,
            priced_on(start, &start.paths.with_one_gap(gap_as_it_went(start))).ok()?,
        ],
        last: ticks_seen(start).ok()?,
    })
}

fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let half = values.len() / 2;
    let upper = *values.get(half)?;
    let is_even = values.len().is_multiple_of(2);
    Some(if is_even {
        (values[half - 1] + upper) / 2.0
    } else {
        upper
    })
}

fn counted(days: &[(Stands, Option<Ticks>)]) -> Value {
    let count = |holds: &dyn Fn(&Stands) -> bool| days.iter().filter(|(day, _)| holds(day)).count();
    let ticks = || days.iter().filter_map(|(_, ticks)| *ticks);
    let over = ticks()
        .map(Ticks::rupees_over)
        .filter(|over| over.is_finite());
    json!({
        "days": days.len(),
        "real_less_the_middle_in_rupees": median(over.collect()),
        "same_tick_as_the_middle": ticks().filter(|ticks| ticks.real == ticks.middle).count(),
        "within_90": count(&|day| day.is_within(FIVE_IN_100)),
        "within_the_half": count(&|day| day.is_within(A_HALF)),
        "below_the_edge": count(&|day| day.is_below(EDGE)),
        "above_the_edge": count(&|day| day.is_above(EDGE)),
        "above_the_middle": count(&|day| 2 * day.under > day.of),
    })
}

fn last_trades(seen: &[SwapSeen]) -> Value {
    let each = PRICED.iter().enumerate().skip(1).map(|(of, name)| {
        let mut paid = [0_usize; LAST_TRADES];
        let days = seen.iter().filter(|day| day.days_left == 0);
        let ticks = days.filter_map(|day| day.last[of]);
        for ticks in ticks.filter(|ticks| ticks.middle <= 1.0) {
            paid[(ticks.real as usize).clamp(1, LAST_TRADES) - 1] += 1;
        }
        let [five, ten, fifteen, more] = paid;
        let told = json!({"5": five, "10": ten, "15": fifteen, "more": more});
        (name.to_string(), told)
    });
    Value::Object(each.collect::<Map<String, Value>>())
}

fn groups_told(seen: &[SwapSeen], went: Option<usize>) -> Value {
    let is_it = |day: &SwapSeen, end: usize| match (went, day.went[end]) {
        (None, _) => true,
        (Some(_), None) => false,
        (Some(went), Some(moved)) => [moved < 0.0, moved > 0.0][went],
    };
    let groups = [(BOTH, None), (LEFT[0], Some(0)), (LEFT[1], Some(1))];
    let groups = groups.map(|(group, left)| {
        let days = || {
            let days = seen.iter();
            days.filter(move |day| left.is_none_or(|left| day.days_left == left))
        };
        let priced = PRICED.iter().enumerate().map(|(of, name)| {
            let ends = ENDS.iter().enumerate().map(|(end, (at, _))| {
                let readings = READINGS.iter().enumerate().map(|(reading, name)| {
                    let seen = days().filter(|day| is_it(day, end)).filter_map(|day| {
                        let priced = &day.readings[reading];
                        Some((priced.stands[of][end]?, priced.ticks[of][end]))
                    });
                    (name.to_string(), counted(&seen.collect::<Vec<_>>()))
                });
                let readings = readings.collect::<Map<String, Value>>();
                (at.to_string(), Value::Object(readings))
            });
            let ends = ends.collect::<Map<String, Value>>();
            (name.to_string(), Value::Object(ends))
        });
        let priced = priced.collect::<Map<String, Value>>();
        (group.to_string(), Value::Object(priced))
    });
    Value::Object(groups.into_iter().collect())
}

pub fn swap_json(seen: &[SwapSeen], later: &[WidthSeen], gaps: &[GapSeen]) -> Value {
    let went = WENT.iter().enumerate();
    let went = went.map(|(went, name)| (name.to_string(), groups_told(seen, Some(went))));
    json!({
        "judges": false,
        "expiry_day_closes_by": EXPIRY_DAY_CLOSES_BY,
        "groups": groups_told(seen, None),
        "groups_by_where_the_index_stood_then": went.collect::<Map<String, Value>>(),
        "with_more_days_left": width_json(later),
        "what_the_forward_gains_beyond_the_index": gaps_json(gaps),
        "last_trades_in_paise_on_expiry_day_where_the_paths_say_5": last_trades(seen),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/swap.rs"]
mod tests;
