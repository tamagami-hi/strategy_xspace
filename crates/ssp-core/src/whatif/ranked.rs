use crate::whatif::cloud::{Columns, Edges, edges};
use crate::whatif::paths::Paths;

pub const FIRST: usize = 10;
pub const SCORED_FROM: usize = 15;
pub const SIZED_FROM: usize = 30;
const WIDE_FROM: usize = 5;
const HALF_AFTER: f64 = 30.0;
pub const FALLS_BY: f64 = 10.0;
const NEAR: u8 = 55;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Form {
    Place,
    PlaceAndSize,
    PlaceSizeAndVix,
}

impl Form {
    pub const ALL: [Self; 3] = [Self::Place, Self::PlaceAndSize, Self::PlaceSizeAndVix];

    pub fn name(self) -> &'static str {
        match self {
            Self::Place => "place",
            Self::PlaceAndSize => "place_and_size",
            Self::PlaceSizeAndVix => "place_size_and_vix",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotRanked {
    TooEarly,
    NoIndex,
}

impl NotRanked {
    pub fn name(self) -> &'static str {
        match self {
            Self::TooEarly => "too_early",
            Self::NoIndex => "no_index",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Kept<'a> {
    pub spots: Columns<'a>,
    pub edges: &'a Edges,
    pub runs_from: Vec<usize>,
}

impl<'a> Kept<'a> {
    pub fn of(paths: &'a Paths, edges: &'a Edges) -> Self {
        let runs = paths.runs.iter();
        Self {
            spots: paths.spots(),
            edges,
            runs_from: runs.map(|drawn| drawn.run.from - paths.from).collect(),
        }
    }

    fn run_from(&self, minute: usize) -> usize {
        let began = self.runs_from.iter().copied();
        began
            .filter(|from| *from < minute)
            .max()
            .unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Came<'a> {
    pub index: &'a [Option<f64>],
    pub vix: Option<(f64, &'a [f32])>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ranked {
    pub until: usize,
    pub away: Vec<f64>,
    pub first: Vec<usize>,
}

pub fn score(away: f64) -> u8 {
    match away.is_nan() {
        true => 1,
        false => (100.0 * (-FALLS_BY * away * away).exp()).round().max(1.0) as u8,
    }
}

impl Ranked {
    pub fn one_is_near(&self) -> bool {
        let nearest = self.first.first();
        nearest.is_some_and(|path| score(self.away[*path]) > NEAR)
    }
}

fn places(kept: &Kept<'_>, index: &[Option<f64>], until: usize) -> Option<Vec<f64>> {
    let edges = kept.edges;
    let half = |minute: usize| f64::from(edges.upper[minute] - edges.lower[minute]) / 2.0;
    let least = half(WIDE_FROM);
    let mut width = least;
    let (mut squares, mut weights) = (vec![0.0; kept.spots.paths()], 0.0);
    for (minute, real) in index.iter().enumerate().take(until + 1).skip(1) {
        if !half(minute).is_nan() {
            width = half(minute).max(least);
        }
        let Some(real) = real else {
            continue;
        };
        let weight = 0.5_f64.powf((until - minute) as f64 / HALF_AFTER);
        weights += weight;
        for (square, value) in squares.iter_mut().zip(kept.spots.at(minute)) {
            *square += weight * ((f64::from(*value) - real) / width).powi(2);
        }
    }
    squares.iter_mut().for_each(|square| *square /= weights);
    (weights > 0.0).then_some(squares)
}

fn sizes(kept: &Kept<'_>, index: &[Option<f64>], until: usize) -> Option<(f64, Vec<f32>)> {
    let from = kept.run_from(until);
    if until < from + SIZED_FROM {
        return None;
    }
    let (mut real, mut paths) = (0.0, vec![0.0_f64; kept.spots.paths()]);
    for minute in from + 1..=until {
        let Some((before, now)) = index[minute - 1].zip(index[minute]) else {
            continue;
        };
        real += (now / before).ln().powi(2);
        let moves = kept.spots.at(minute - 1).iter().zip(kept.spots.at(minute));
        for (sum, (before, now)) in paths.iter_mut().zip(moves) {
            *sum += f64::from(now / before).ln().powi(2);
        }
    }
    let size = |sum: f64| sum.ln() / 2.0;
    let paths = paths.into_iter().map(|sum| size(sum) as f32).collect();
    (real > 0.0).then(|| (size(real), paths))
}

fn beside(real: f64, paths: &[f32]) -> Option<Vec<f64>> {
    let around = edges(&Columns::of(paths.len(), paths));
    let half = f64::from(around.upper[0] - around.lower[0]) / 2.0;
    let away = |value: &f32| ((f64::from(*value) - real) / half).powi(2);
    (half > 0.0 && half.is_finite()).then(|| paths.iter().map(away).collect())
}

pub fn ranked(form: Form, kept: &Kept<'_>, came: &Came<'_>) -> Result<Ranked, NotRanked> {
    let last = came.index.len().saturating_sub(1);
    let until = last.min(kept.spots.minutes() - 1);
    if until < SCORED_FROM {
        return Err(NotRanked::TooEarly);
    }
    let place = places(kept, came.index, until).ok_or(NotRanked::NoIndex)?;
    let size = || sizes(kept, came.index, until).and_then(|(real, paths)| beside(real, &paths));
    let vix = || came.vix.and_then(|(real, paths)| beside(real, paths));
    let parts = match form {
        Form::Place => [Some(place), None, None],
        Form::PlaceAndSize => [Some(place), size(), None],
        Form::PlaceSizeAndVix => [Some(place), size(), vix()],
    };
    let parts: Vec<Vec<f64>> = parts.into_iter().flatten().collect();
    let of = |path: usize| parts.iter().map(|part| part[path]).sum::<f64>() / parts.len() as f64;
    let away: Vec<f64> = (0..kept.spots.paths())
        .map(|path| of(path).sqrt())
        .collect();
    let nan_last = |path: &usize| match away[*path] {
        away if away.is_nan() => f64::INFINITY,
        away => away,
    };
    let mut first: Vec<usize> = (0..away.len()).collect();
    first.sort_by(|a, b| nan_last(a).total_cmp(&nan_last(b)));
    first.truncate(FIRST);
    Ok(Ranked { until, away, first })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/ranked.rs"]
mod tests;
