const ONE_IN: usize = 100;
pub const INNER: [usize; 2] = [5, 25];
pub const STEPS: usize = 160;
const A_LITTLE: f32 = 0.02;
const LEVELS: usize = 8;

#[derive(Debug, Clone, Copy)]
pub struct Columns<'a> {
    count: usize,
    values: &'a [f32],
}

impl<'a> Columns<'a> {
    pub fn of(count: usize, values: &'a [f32]) -> Self {
        Self { count, values }
    }

    pub fn paths(&self) -> usize {
        self.count
    }

    pub fn minutes(&self) -> usize {
        self.values.len() / self.count
    }

    pub fn at(&self, minute: usize) -> &'a [f32] {
        &self.values[minute * self.count..(minute + 1) * self.count]
    }

    pub fn path(&self, path: usize) -> Vec<f32> {
        let along = self.values.iter().skip(path).step_by(self.count);
        along.copied().collect()
    }

    pub fn stood_by(&self, minute: usize) -> Vec<f32> {
        let mut stood = self.at(0).to_vec();
        for at in 1..=minute {
            let later = stood.iter_mut().zip(self.at(at));
            for (stood, value) in later.filter(|(_, value)| !value.is_nan()) {
                *stood = *value;
            }
        }
        stood
    }

    fn known(&self, minute: usize) -> Vec<f32> {
        let values = self.at(minute).iter().copied();
        values.filter(|value| !value.is_nan()).collect()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Edges {
    pub lower: Vec<f32>,
    pub middle: Vec<f32>,
    pub upper: Vec<f32>,
    pub inner: [[Vec<f32>; 2]; INNER.len()],
}

fn places(known: usize) -> [usize; LEVELS] {
    let outside = |in_a_hundred: usize| (known * in_a_hundred / ONE_IN).max(1);
    let [edge, ninety, half] = [1, INNER[0], INNER[1]].map(outside);
    [
        edge - 1,
        ninety - 1,
        half - 1,
        (known - 1) / 2,
        known / 2,
        known - half,
        known - ninety,
        known - edge,
    ]
}

fn placed(values: &mut [f32], from: usize, places: &[usize], levels: &mut [f32]) {
    let Some(&place) = places.get(places.len() / 2) else {
        return;
    };
    let (below, level, above) = values.select_nth_unstable_by(place - from, f32::total_cmp);
    let level = if level.is_finite() { *level } else { f32::NAN };
    let first = places.partition_point(|at| *at < place);
    let next = places.partition_point(|at| *at <= place);
    levels[first..next].fill(level);
    placed(below, from, &places[..first], &mut levels[..first]);
    placed(above, place + 1, &places[next..], &mut levels[next..]);
}

fn levels(values: &mut [f32]) -> [f32; LEVELS] {
    let mut levels = [f32::NAN; LEVELS];
    if !values.is_empty() {
        let places = places(values.len());
        placed(values, 0, &places, &mut levels);
    }
    levels
}

struct Ended {
    first: Vec<f32>,
    last: Vec<f32>,
}

impl Ended {
    fn beyond(&mut self, values: &[f32], trades: impl Fn(usize) -> bool) -> Vec<f32> {
        let mut counted = Vec::with_capacity(values.len());
        let stood = self.first.iter_mut().zip(&mut self.last);
        for (path, (value, (first, last))) in values.iter().zip(stood).enumerate() {
            if !value.is_nan() {
                if first.is_nan() {
                    *first = *value;
                }
                *last = *value;
                counted.push(*value);
            } else if trades(path) {
                continue;
            } else if *last < *first {
                counted.push(f32::NEG_INFINITY);
            } else if !last.is_nan() {
                counted.push(f32::INFINITY);
            }
        }
        counted
    }
}

pub fn edges(columns: &Columns<'_>) -> Edges {
    edges_beside(columns, columns)
}

pub fn edges_beside(columns: &Columns<'_>, index: &Columns<'_>) -> Edges {
    let mut edges = Edges::default();
    let mut ended = Ended {
        first: vec![f32::NAN; columns.paths()],
        last: vec![f32::NAN; columns.paths()],
    };
    for minute in 0..columns.minutes() {
        let mut values = ended.beyond(columns.at(minute), |path| !index.at(minute)[path].is_nan());
        let found = levels(&mut values);
        let [lower, ninety, half, below, above, half_up, ninety_up, upper] = found;
        edges.lower.push(lower);
        edges.upper.push(upper);
        let sides = [[ninety, ninety_up], [half, half_up]];
        for (levels, level) in edges.inner.iter_mut().flatten().zip(sides.concat()) {
            levels.push(level);
        }
        edges.middle.push(below + (above - below) / 2.0);
    }
    edges
}

#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    pub from: f32,
    pub step: f32,
    pub counts: Vec<[u16; STEPS]>,
    pub beyond: Vec<[u16; 2]>,
}

pub fn grid(columns: &Columns<'_>, edges: &Edges) -> Grid {
    let least = edges.lower.iter().copied().fold(f32::INFINITY, f32::min);
    let most = edges
        .upper
        .iter()
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    let outside = A_LITTLE * (most - least);
    let from = least - outside;
    let step = (most + outside - from) / STEPS as f32;
    let (mut counts, mut beyond) = (Vec::new(), Vec::new());
    for minute in 0..columns.minutes() {
        let (mut inside, mut out) = ([0; STEPS], [0; 2]);
        for value in columns.known(minute) {
            let place = ((value - from) / step).floor();
            match place {
                place if place < 0.0 => out[0] += 1,
                place if place >= STEPS as f32 => out[1] += 1,
                place => inside[(place as usize).min(STEPS - 1)] += 1,
            }
        }
        counts.push(inside);
        beyond.push(out);
    }
    Grid {
        from,
        step,
        counts,
        beyond,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/cloud.rs"]
mod tests;
