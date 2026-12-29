use crate::whatif::fades::GAP;
use crate::whatif::form::Way;
use crate::whatif::judging::Start;
use crate::whatif::later::Later;
use crate::whatif::played::PlayedDay;
use crate::whatif::priced_seen::{ENDS, WENT, minutes_asked};
use crate::whatif::redraw::{SEED, drawn, middle_90};
use crate::whatif::swap::{gap_as_it_went, went};
use serde_json::{Map, Value, json};

const REDRAWS: usize = 2_000;
const LAST_TWO: [&str; 2] = ["expiry_day", "1_day_left"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Gained {
    pub way: Way,
    pub real: f64,
    pub on_the_paths: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GapSeen {
    pub days_left: usize,
    pub gained: [Option<Gained>; ENDS.len()],
}

pub fn gap_seen<D: PlayedDay>(start: &Start<'_, D>) -> GapSeen {
    let (paths, day) = (start.paths, start.known.day());
    let real = start.way.column().path(0);
    let (gap, moved) = (gap_as_it_went(start), went(&real));
    let minutes = minutes_asked(paths);
    let way_of = |moved: f64| Way::of(0.0, moved);
    let level = f64::from(real[0]);
    let of = |end: usize| {
        let (minute, moved) = (minutes[end]?, moved[end]?);
        let gained = |path: usize| {
            let begins = f64::from(paths.spot(0)[path]);
            let ends = f64::from(paths.spot(minute)[path]);
            let small = paths.small(path, minute)[GAP] - paths.small(path, 0)[GAP];
            (way_of(ends - begins) == way_of(moved) && ends.is_finite()).then_some(small)
        };
        let alike: Vec<f64> = (0..paths.count).filter_map(gained).collect();
        let on_the_paths = level * alike.iter().sum::<f64>() / alike.len() as f64;
        let real = level * gap[minute];
        (real.is_finite() && on_the_paths.is_finite()).then_some(Gained {
            way: way_of(moved),
            real,
            on_the_paths,
        })
    };
    GapSeen {
        days_left: day.days_left,
        gained: std::array::from_fn(of),
    }
}

fn told(days: &[Gained]) -> Value {
    let mean = |of: fn(&Gained) -> f64| days.iter().map(of).sum::<f64>() / days.len() as f64;
    let more = |day: &Gained| day.real - day.on_the_paths;
    let mut again = Vec::new();
    if !days.is_empty() {
        drawn(days.len(), REDRAWS, SEED, |counts| {
            let taken = days.iter().zip(counts);
            let taken = taken.map(|(day, count)| more(day) * f64::from(*count));
            again.push(taken.sum::<f64>() / days.len() as f64);
        });
    }
    json!({
        "days": days.len(),
        "the_real_one_in_points": mean(|day| day.real),
        "on_the_paths_in_points": mean(|day| day.on_the_paths),
        "the_real_one_more_by": mean(more),
        "range": middle_90(again),
    })
}

pub fn gaps_json(seen: &[GapSeen]) -> Value {
    let name = |days_left: usize| match Later::of(days_left) {
        Some(later) => later.name(),
        None => LAST_TWO[days_left],
    };
    let names = LAST_TWO.into_iter().chain(Later::ALL.map(Later::name));
    let groups = names.map(|group| {
        let ends = ENDS.iter().enumerate().map(|(end, (at, _))| {
            let ways = Way::ALL.iter().zip(WENT).map(|(way, went)| {
                let its = seen.iter().filter(|day| name(day.days_left) == group);
                let its = its.filter_map(|day| day.gained[end]);
                let its: Vec<Gained> = its.filter(|gained| gained.way == *way).collect();
                (went.to_string(), told(&its))
            });
            (at.to_string(), Value::Object(ways.collect()))
        });
        (group.to_string(), Value::Object(ends.collect()))
    });
    Value::Object(groups.collect::<Map<String, Value>>())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/gap_gains.rs"]
mod tests;
