use crate::whatif::breaks::{WholeDays, above_the_middle};
use crate::whatif::events::Entered;
use crate::whatif::judging::Start;
use crate::whatif::last_hour::size;
use crate::whatif::luck::Stands;
use crate::whatif::played::PlayedDay;
use crate::whatif::spot::MINUTE;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

const HOUR: usize = 60;
const LEAST_MINUTES: usize = 15;
const JUST_BEFORE: usize = 5;
const NEAREST: usize = 10;
pub const SPANS: [&str; 2] = ["the_hour_before", "the_hour_from_it_on"];

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Planned {
    days: BTreeMap<Date, Option<u16>>,
}

impl Planned {
    pub fn of(entered: &[Entered]) -> Self {
        let mut days: BTreeMap<Date, Option<u16>> = BTreeMap::new();
        for event in entered {
            let minute = event.minute();
            let held = days.entry(event.date).or_insert(minute);
            if *held != minute {
                *held = None;
            }
        }
        Self { days }
    }

    fn minutes(&self) -> BTreeSet<u16> {
        self.days.values().flatten().copied().collect()
    }

    pub fn is_empty(&self) -> bool {
        self.days.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HourSeen {
    pub date: Date,
    pub minute: u16,
    pub has_event: bool,
    pub has_another: bool,
    pub minutes_before: usize,
    pub sizes: [Option<Stands>; SPANS.len()],
    pub vix: [Option<f64>; SPANS.len()],
}

pub fn hours_seen<D: PlayedDay>(
    start: &Start<'_, D>,
    days: &WholeDays,
    planned: &Planned,
) -> Vec<HourSeen> {
    let (known, from) = (start.known, start.paths.from);
    let date = known.date();
    let opens = usize::from(known.minute()) - from;
    let entered = planned.days.get(&date);
    let of = |minute: u16| {
        let at = usize::from(minute).checked_sub(opens)?;
        let spans = [(at.saturating_sub(HOUR).max(from), at), (at, at + HOUR)];
        let sizes = spans.map(|(first, last)| {
            let whole = first >= from && last >= first + LEAST_MINUTES;
            let real = size(days.real.get(first..=last).filter(|_| whole)?);
            let paths = days.paths.iter().filter_map(|logs| logs.get(first..=last));
            Some(Stands::among(paths.map(size), real))
        });
        let vix = |at: usize| {
            let ends = known.hours().open + at as u64 * MINUTE;
            start.day.closes(ends).vix
        };
        let before = at.checked_sub(JUST_BEFORE)?;
        let vix = [
            (at.saturating_sub(HOUR).max(1), before),
            (before, at + HOUR),
        ]
        .map(|(then, now)| Some((vix(now)? / vix(then)?).ln()));
        let has_event = entered == Some(&Some(minute));
        Some(HourSeen {
            date,
            minute,
            has_event,
            has_another: entered.is_some() && !has_event,
            minutes_before: at.saturating_sub(from).min(HOUR),
            sizes,
            vix,
        })
    };
    planned.minutes().into_iter().filter_map(of).collect()
}

fn mean(values: impl Iterator<Item = f64>) -> Option<f64> {
    let (sum, count) = values.fold((0.0, 0.0), |(sum, count), value| (sum + value, count + 1.0));
    (count > 0.0).then(|| sum / count)
}

fn told(group: &'static str, days: &[&HourSeen]) -> Value {
    let spans = SPANS.iter().enumerate().map(|(span, name)| {
        let stands: Vec<Stands> = days.iter().filter_map(|day| day.sizes[span]).collect();
        let mark = above_the_middle(("anticipation", name, group), &stands);
        let mut told = Map::new();
        told.insert("size".to_string(), mark.json());
        let vix = mean(days.iter().filter_map(|day| day.vix[span]));
        told.insert("india_vix_changed_by_log".to_string(), json!(vix));
        (name.to_string(), Value::Object(told))
    });
    Value::Object(spans.collect::<Map<String, Value>>())
}

pub fn hours_json(seen: &[HourSeen]) -> Value {
    if seen.is_empty() {
        return json!("no events given");
    }
    let events: Vec<&HourSeen> = seen.iter().filter(|day| day.has_event).collect();
    let nearest = events.iter().flat_map(|event| {
        let plain = seen.iter();
        let plain = plain.filter(|day| !day.has_event && !day.has_another);
        let mut plain: Vec<&HourSeen> = plain.filter(|day| day.minute == event.minute).collect();
        plain.sort_by_key(|day| ((day.date - event.date).whole_days().abs(), day.date));
        plain.truncate(NEAREST);
        plain
    });
    let mut nearest: Vec<&HourSeen> = nearest.collect();
    nearest.sort_by_key(|day| (day.date, day.minute));
    nearest.dedup_by_key(|day| (day.date, day.minute));
    let days: Vec<String> = events.iter().map(|day| day.date.to_string()).collect();
    let mut before: BTreeMap<usize, usize> = BTreeMap::new();
    for day in &events {
        *before.entry(day.minutes_before).or_default() += 1;
    }
    json!({
        "days": days,
        "days_by_minutes_before": before,
        "with_an_event": told("with_an_event", &events),
        "the_nearest_without_one": told("without", &nearest),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/planned.rs"]
mod tests;
