use crate::whatif::judging::Start;
use crate::whatif::mark::EDGE;
use crate::whatif::paths::{EachDay, each_day};
use crate::whatif::real_way::moves;
use crate::whatif::seen::ENDS;
use serde_json::{Map, Value, json};
use time::Date;

pub const SIDES: [&str; 2] = ["below", "above"];
const SIGNS: [f64; SIDES.len()] = [1.0, -1.0];
const ONE_IN_100: f64 = 1.0 / EDGE as f64;
const LEAST_WHOLE: f64 = 0.9;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnEdge {
    pub drawn_beyond: bool,
    pub beyond: bool,
    pub days: usize,
    pub heaviest: f64,
    pub moves_without_it: Option<f64>,
    pub drawn_off: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtAnEnd {
    pub worth: f64,
    pub edges: [AnEdge; SIDES.len()],
}

#[derive(Debug, Clone, PartialEq)]
pub struct DaysBehindSeen {
    pub date: Date,
    pub days_left: usize,
    pub ends: [Option<AtAnEnd>; ENDS.len()],
}

type Weighed = Vec<(f64, f64)>;

fn weighed(lines: impl Iterator<Item = (f64, f64)>) -> Weighed {
    let mut lines: Weighed = lines.filter(|(_, weight)| *weight > 0.0).collect();
    lines.sort_by(|a, b| a.0.total_cmp(&b.0));
    let whole: f64 = lines.iter().map(|(_, weight)| weight).sum();
    lines.iter_mut().for_each(|(_, weight)| *weight /= whole);
    lines
}

fn outermost(lines: &[(f64, f64)]) -> &[(f64, f64)] {
    let mut so_far = 0.0;
    let reaches = lines.iter().position(|(_, weight)| {
        so_far += weight;
        so_far >= ONE_IN_100
    });
    &lines[..reaches.map_or(lines.len(), |last| last + 1)]
}

fn edge(lines: &[(f64, f64)]) -> Option<f64> {
    outermost(lines).last().map(|(moved, _)| *moved)
}

fn apart(one: f64, other: f64) -> Option<f64> {
    let apart = (one - other) / other.abs();
    apart.is_finite().then_some(apart)
}

fn beyond(lines: &[(f64, f64)], real: f64) -> bool {
    let up_to = lines.iter().take_while(|(moved, _)| *moved <= real);
    up_to.map(|(_, weight)| weight).sum::<f64>() < ONE_IN_100
}

fn an_edge(lines: &Weighed, drawn: &[f64], real: f64) -> Option<AnEdge> {
    let outer = outermost(lines);
    let before = |at: usize| outer[..at].iter().map(|(_, weight)| weight).sum::<f64>();
    let shares = outer.iter().enumerate();
    let shares = shares.map(|(at, (_, weight))| weight.min(ONE_IN_100 - before(at)) / ONE_IN_100);
    let (at, heaviest) = shares.enumerate().max_by(|a, b| a.1.total_cmp(&b.1))?;
    let mut without = lines.clone();
    without.remove(at);
    let (weighted, without) = (edge(lines)?, edge(&weighed(without.into_iter())));
    let place = (drawn.len() / EDGE).max(1);
    let up_to = drawn.iter().take_while(|moved| **moved <= real).count();
    Some(AnEdge {
        drawn_beyond: up_to < place,
        beyond: beyond(lines, real),
        days: outer.len(),
        heaviest,
        moves_without_it: without.and_then(|without| apart(without, weighted)),
        drawn_off: apart(*drawn.get(place - 1)?, weighted),
    })
}

fn at_an_end<D>(start: &Start<'_, D>, days: &EachDay, minutes: usize) -> Option<AtAnEnd> {
    let real = moves(&start.way.column(), minutes).ranked[0];
    let drawn = moves(&start.paths.spots(), minutes).ranked;
    let lines = moves(&days.lines.spots(), minutes).ranked;
    let missing = days.lines.spot(minutes).iter().map(|level| level.is_nan());
    let lost = missing
        .zip(&days.ends_early)
        .map(|(missing, early)| missing && *early);
    let lines: Vec<(f64, f64, bool)> = lines
        .into_iter()
        .zip(&days.weights)
        .zip(lost)
        .map(|((moved, weight), lost)| (moved, *weight, lost || moved.is_nan()))
        .collect();
    let whole: f64 = lines.iter().map(|(_, weight, _)| weight).sum();
    let kept = lines.iter().filter(|(_, _, lost)| !lost);
    let lines: Weighed = kept.map(|(moved, weight, _)| (*moved, *weight)).collect();
    let share = lines.iter().map(|(_, weight)| weight).sum::<f64>() / whole;
    if real.is_nan() || share.is_nan() || share < LEAST_WHOLE {
        return None;
    }
    let edges = SIGNS.map(|sign| {
        let lines = weighed(lines.iter().map(|(moved, weight)| (sign * moved, *weight)));
        let mut drawn: Vec<f64> = drawn.iter().map(|moved| sign * moved).collect();
        drawn.retain(|moved| !moved.is_nan());
        drawn.sort_by(f64::total_cmp);
        an_edge(&lines, &drawn, sign * real)
    });
    let [below, above] = edges;
    let squares = weighed(lines.into_iter()).into_iter();
    Some(AtAnEnd {
        worth: 1.0 / squares.map(|(_, weight)| weight * weight).sum::<f64>(),
        edges: [below?, above?],
    })
}

pub fn days_behind<D>(start: &Start<'_, D>) -> Option<DaysBehindSeen> {
    if !start.behind.form.whole {
        return None;
    }
    let around = (start.known, start.behind, start.dialled);
    let days = each_day(around, start.paths.from).ok()?;
    let last = start.paths.minutes() - 1;
    let ends = ENDS.map(|(_, minutes)| match minutes {
        None => at_an_end(start, &days, last),
        Some(minutes) if minutes < last => at_an_end(start, &days, minutes),
        Some(_) => None,
    });
    Some(DaysBehindSeen {
        date: start.known.date(),
        days_left: start.known.day().days_left,
        ends,
    })
}

fn told_at(mut values: Vec<f64>, shares: [(&str, f64); 3]) -> Value {
    values.sort_by(f64::total_cmp);
    let last = values.len().saturating_sub(1) as f64;
    let at = |share: f64| values.get((share * last).round() as usize).copied();
    let told = shares.map(|(name, share)| (name.to_string(), json!(at(share))));
    Value::Object(told.into_iter().collect())
}

fn side_told(edges: &[AnEdge]) -> Value {
    let count = |is: fn(&AnEdge) -> bool| edges.iter().filter(|edge| is(edge)).count();
    let low = [
        ("fewest", 0.0),
        ("in_10_of_100_at_most", 0.1),
        ("middle", 0.5),
    ];
    let high = [
        ("middle", 0.5),
        ("in_10_of_100_at_least", 0.9),
        ("most", 1.0),
    ];
    let size = |of: fn(&AnEdge) -> Option<f64>| {
        let sizes = edges.iter().filter_map(of).map(f64::abs);
        told_at(sizes.collect(), high)
    };
    json!({
        "real_beyond_the_drawn_edge": count(|edge| edge.drawn_beyond),
        "real_beyond_the_weighed_edge": count(|edge| edge.beyond),
        "told_otherwise_by_the_two": count(|edge| edge.drawn_beyond != edge.beyond),
        "days_that_make_the_outer_1_in_100": told_at(edges.iter().map(|edge| edge.days as f64).collect(), low),
        "share_of_the_heaviest_of_them": told_at(edges.iter().map(|edge| edge.heaviest).collect(), high),
        "the_edge_moves_without_it_by": size(|edge| edge.moves_without_it),
        "the_drawn_edge_stands_off_by": size(|edge| edge.drawn_off),
    })
}

pub fn days_behind_json(seen: &[DaysBehindSeen]) -> Value {
    let ends = ENDS.iter().enumerate().map(|(end, (name, _))| {
        let ends: Vec<&AtAnEnd> = seen
            .iter()
            .filter_map(|day| day.ends[end].as_ref())
            .collect();
        let worth = ends.iter().map(|end| end.worth).collect();
        let shares = [
            ("fewest", 0.0),
            ("in_10_of_100_at_most", 0.1),
            ("middle", 0.5),
        ];
        let mut of = Map::new();
        of.insert("days".to_string(), json!(ends.len()));
        of.insert("days_not_asked".to_string(), json!(seen.len() - ends.len()));
        of.insert("past_days_worth".to_string(), told_at(worth, shares));
        for (side, name) in SIDES.iter().enumerate() {
            let edges: Vec<AnEdge> = ends.iter().map(|end| end.edges[side]).collect();
            of.insert((*name).to_string(), side_told(&edges));
        }
        ((*name).to_string(), Value::Object(of))
    });
    json!({
        "judges": false,
        "counted_in": "parts of the way from the start to the weighed edge",
        "ends": ends.collect::<Map<String, Value>>(),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/days_behind.rs"]
mod tests;
