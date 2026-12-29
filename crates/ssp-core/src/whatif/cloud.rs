const ONE_IN: usize = 100;
pub const INNER: [usize; 2] = [5, 25];
pub const STEPS: usize = 160;
const A_LITTLE: f32 = 0.02;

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

pub fn placed(values: &mut [f32], place: usize) -> f32 {
    if place >= values.len() {
        return f32::NAN;
    }
    let placed = *values.select_nth_unstable_by(place, f32::total_cmp).1;
    if placed.is_finite() { placed } else { f32::NAN }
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
        let known = values.len();
        let mut both = |in_a_hundred: usize| {
            let outside = (known * in_a_hundred / ONE_IN).max(1);
            [outside - 1, known.wrapping_sub(outside)].map(|place| placed(&mut values, place))
        };
        let [lower, upper] = both(1);
        edges.lower.push(lower);
        edges.upper.push(upper);
        for (inner, in_a_hundred) in edges.inner.iter_mut().zip(INNER) {
            let sides = inner.iter_mut().zip(both(in_a_hundred));
            sides.for_each(|(levels, level)| levels.push(level));
        }
        let two = [known.wrapping_sub(1) / 2, known / 2];
        let [below, above] = two.map(|place| placed(&mut values, place));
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
