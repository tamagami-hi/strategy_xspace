use crate::whatif::past::MARK_EVERY;

pub const SMALL: usize = 3;
pub const GAP: usize = 0;
pub const TILT: usize = 1;
pub const BEND: usize = 2;
pub type Small = [f64; SMALL];
pub type Read = [Option<f64>; SMALL];

const EVERY: usize = MARK_EVERY as usize;
const NOTHING: Small = [0.0; SMALL];
pub const UNREAD: Read = [None; SMALL];
const MARKS_FIRST: usize = 3;
const MARKS_APART: [usize; 4] = [3, 6, 12, 24];
const SHORTEST_HALF: f64 = 5.0;
const NEXT_HALF: f64 = 1.25;
const HALVES: usize = 31;

fn small(of: impl Fn(usize) -> f64) -> Small {
    std::array::from_fn(of)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stood {
    read: Vec<Read>,
    held: Vec<Small>,
    means: Vec<Small>,
}

impl Stood {
    pub fn of(read: Vec<Read>) -> Self {
        let first = small(|of| {
            let known = read.iter().find_map(|mark| mark[of]);
            known.unwrap_or_default()
        });
        let (mut last, mut sums, mut counts) = (first, NOTHING, NOTHING);
        let (mut held, mut means) = (Vec::new(), Vec::new());
        for mark in &read {
            for of in 0..SMALL {
                if let Some(read) = mark[of] {
                    last[of] = read;
                    sums[of] += read;
                    counts[of] += 1.0;
                }
            }
            held.push(last);
            means.push(small(|of| sums[of] / counts[of]));
        }
        Self { read, held, means }
    }

    fn at(&self, minute: usize) -> Small {
        let last = self.held.len() - 1;
        let below = self.held[(minute / EVERY).min(last)];
        let above = self.held[(minute / EVERY + 1).min(last)];
        let share = (minute % EVERY) as f64 / EVERY as f64;
        small(|of| below[of] + share * (above[of] - below[of]))
    }

    pub fn off(&self, minute: usize, since: usize) -> Small {
        let (now, then) = (self.at(minute), self.at(since));
        let mean = self.means[(since / EVERY).min(self.means.len() - 1)];
        small(|of| {
            now[of]
                - if mean[of].is_nan() {
                    then[of]
                } else {
                    mean[of]
                }
        })
    }

    pub fn off_now(&self, now: Read) -> Small {
        let last = self.held.len() - 1;
        let (held, mean) = (self.held[last], self.means[last]);
        small(|of| {
            let off = now[of].unwrap_or(held[of]) - mean[of];
            if off.is_nan() { 0.0 } else { off }
        })
    }

    pub fn is_never_read(&self, of: usize) -> bool {
        self.read.iter().all(|mark| mark[of].is_none())
    }
}

fn left_after(half: f64, minutes: usize) -> f64 {
    0.5_f64.powf(minutes as f64 / half)
}

pub fn halves<'a>(days: impl Iterator<Item = &'a Stood>) -> Small {
    let mut sums = [[(0.0, 0.0); MARKS_APART.len()]; SMALL];
    for day in days {
        for (at, mean) in day.means.iter().enumerate().skip(MARKS_FIRST) {
            for (apart, marks) in MARKS_APART.into_iter().enumerate() {
                let Some(later) = day.read.get(at + marks) else {
                    continue;
                };
                for of in 0..SMALL {
                    if let Some((now, then)) = day.read[at][of].zip(later[of]) {
                        let (off, then) = (now - mean[of], then - mean[of]);
                        let (squares, both) = &mut sums[of][apart];
                        (*squares, *both) = (*squares + off * off, *both + off * then);
                    }
                }
            }
        }
    }
    small(|of| {
        let missed = |half: f64| -> f64 {
            let each = sums[of].iter().zip(MARKS_APART);
            each.map(|((squares, both), marks)| {
                let left = left_after(half, marks * EVERY);
                left * (left * squares - 2.0 * both)
            })
            .sum()
        };
        let tried = (0..HALVES).map(|step| SHORTEST_HALF * NEXT_HALF.powi(step as i32));
        let least = tried.min_by(|a, b| missed(*a).total_cmp(&missed(*b)));
        least.unwrap_or(SHORTEST_HALF)
    })
}

#[derive(Debug, Clone, PartialEq)]
struct RunOf {
    from: usize,
    days: Vec<Vec<[f32; SMALL]>>,
    taken: Vec<u32>,
    off: Vec<[f32; SMALL]>,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Fades {
    pub halves: Small,
    now: Small,
    left: Vec<Small>,
    runs: Vec<RunOf>,
    gap: Option<Vec<f64>>,
}

impl Fades {
    pub fn new(halves: Small, now: Small) -> Self {
        Self {
            halves,
            now,
            ..Self::default()
        }
    }

    pub fn add_run<'a>(
        &mut self,
        (from, to, after): (usize, usize, usize),
        days: impl Iterator<Item = Option<&'a Stood>>,
        paths: usize,
    ) {
        let of = |day: Option<&Stood>| -> Vec<[f32; SMALL]> {
            let minutes = day.iter().flat_map(|day| {
                (from..=to).map(move |minute| day.off(minute, from).map(|off| off as f32))
            });
            minutes.collect()
        };
        for minutes in self.left.len()..=to - from {
            let halves = self.halves;
            self.left.push(small(|of| left_after(halves[of], minutes)));
        }
        self.runs.push(RunOf {
            from: from - after,
            days: days.map(of).collect(),
            taken: vec![0; paths],
            off: vec![[0.0; SMALL]; paths],
        });
    }

    pub fn begin(&mut self, (run, path): (usize, usize), day: usize) -> Small {
        let moved = self.faded(path, self.runs[run].from);
        let now = self.now;
        let run = &mut self.runs[run];
        run.taken[path] = day as u32;
        let then = run.days[day].first().copied().unwrap_or_default();
        run.off[path] = std::array::from_fn(|of| (now[of] + moved[of]) as f32 - then[of]);
        moved
    }

    pub(super) fn without(mut self, of: usize) -> Self {
        self.now[of] = 0.0;
        for run in &mut self.runs {
            let each = run.days.iter_mut().flatten().chain(&mut run.off);
            each.for_each(|small| small[of] = 0.0);
        }
        self
    }

    pub fn with_one_gap(self, gap: Vec<f64>) -> Self {
        Self {
            gap: Some(gap),
            ..self
        }
    }

    pub fn at(&self, path: usize, minute: usize) -> Small {
        let mut small = self.faded(path, minute);
        if let Some(gap) = &self.gap {
            small[GAP] = gap[minute.min(gap.len() - 1)];
        }
        small
    }

    fn faded(&self, path: usize, minute: usize) -> Small {
        let Some(run) = self.runs.iter().rev().find(|run| run.from < minute) else {
            return NOTHING;
        };
        let since = minute - run.from;
        let day = run.days.get(run.taken[path] as usize);
        let Some(then) = day.and_then(|day| day.get(since)) else {
            return NOTHING;
        };
        let (left, off) = (self.left[since], run.off[path]);
        small(|of| f64::from(then[of]) + left[of] * f64::from(off[of]) - self.now[of])
    }

    pub fn only(&self, wanted: &[usize]) -> Self {
        let runs = self.runs.iter().map(|run| {
            let taken = wanted.iter().map(|path| run.taken[*path] as usize);
            RunOf {
                from: run.from,
                days: taken.map(|day| run.days[day].clone()).collect(),
                taken: (0..wanted.len() as u32).collect(),
                off: wanted.iter().map(|path| run.off[*path]).collect(),
            }
        });
        Self {
            runs: runs.collect(),
            left: self.left.clone(),
            gap: self.gap.clone(),
            ..*self
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/fades.rs"]
pub(crate) mod tests;
