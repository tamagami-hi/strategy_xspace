use crate::whatif::judging::Start;
use crate::whatif::luck::Stands;
use crate::whatif::mark::{EDGE, FIVE_IN_100};
use crate::whatif::paths::{Swap, swapped};
use crate::whatif::played::PlayedDay;
use crate::whatif::priced_seen::{
    BOTH, ENDS, EXPIRY_DAY_CLOSES_BY, LEFT, MOST_DAYS_LEFT, PRICED, PricedSeen, Ticks, priced_on,
    ticks_seen,
};
use serde_json::{Map, Value, json};
use time::Date;

pub const READINGS: [&str; 4] = [
    "as_judged",
    "the_index_as_it_went",
    "volatility_as_the_rule_says",
    "both",
];
const A_HALF: usize = 4;
const LAST_TRADES: usize = 4;

#[derive(Debug, Clone, PartialEq)]
pub struct SwapSeen {
    pub date: Date,
    pub days_left: usize,
    pub readings: [PricedSeen; READINGS.len()],
    pub last: [Option<Ticks>; PRICED.len()],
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
        readings: [
            priced_on(start, start.paths).ok()?,
            of(true, false)?,
            of(false, true)?,
            of(true, true)?,
        ],
        last: ticks_seen(start).ok()?,
    })
}

fn counted(stands: &[Stands]) -> Value {
    let count = |holds: &dyn Fn(&Stands) -> bool| stands.iter().filter(|day| holds(day)).count();
    json!({
        "days": stands.len(),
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

pub fn swap_json(seen: &[SwapSeen]) -> Value {
    let groups = [(BOTH, None), (LEFT[0], Some(0)), (LEFT[1], Some(1))];
    let groups = groups.map(|(group, left)| {
        let days = || {
            let days = seen.iter();
            days.filter(move |day| left.is_none_or(|left| day.days_left == left))
        };
        let priced = PRICED.iter().enumerate().map(|(of, name)| {
            let ends = ENDS.iter().enumerate().map(|(end, (at, _))| {
                let readings = READINGS.iter().enumerate().map(|(reading, name)| {
                    let stands = days().filter_map(|day| day.readings[reading].stands[of][end]);
                    let stands: Vec<Stands> = stands.collect();
                    (name.to_string(), counted(&stands))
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
    json!({
        "judges": false,
        "expiry_day_closes_by": EXPIRY_DAY_CLOSES_BY,
        "groups": groups.into_iter().collect::<Map<String, Value>>(),
        "last_trades_in_paise_on_expiry_day_where_the_paths_say_5": last_trades(seen),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/swap.rs"]
mod tests;
