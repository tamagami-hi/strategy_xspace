use crate::whatif::clock::LeastDays;
use time::Date;

pub type Squares = Vec<Option<f64>>;

const OPENING_SLOTS: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Memory {
    AllAlike,
    Halving(u16),
}

impl Memory {
    pub const TRIED: [Self; 6] = [
        Self::AllAlike,
        Self::Halving(1_000),
        Self::Halving(500),
        Self::Halving(250),
        Self::Halving(125),
        Self::Halving(60),
    ];

    pub fn name(self) -> String {
        match self {
            Self::AllAlike => "all_alike".to_string(),
            Self::Halving(days) => format!("halving_every_{days}_days"),
        }
    }

    fn kept_a_day(self) -> f64 {
        match self {
            Self::AllAlike => 1.0,
            Self::Halving(days) => 0.5_f64.powf(1.0 / f64::from(days)),
        }
    }

    pub(super) fn weight(self, days_since: usize) -> f64 {
        match self {
            Self::AllAlike => 1.0,
            Self::Halving(days) => 0.5_f64.powf(days_since as f64 / f64::from(days)),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DaySquares {
    pub date: Date,
    pub slots: Squares,
    pub averaging_opens: Squares,
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Usual {
    slots: Vec<(f64, f64)>,
}

impl Usual {
    fn of<'a>(days: impl Iterator<Item = &'a Squares>, memory: Memory) -> Self {
        let mut usual = Self::default();
        for day in days {
            usual.learn(day, memory);
        }
        usual
    }

    fn learn(&mut self, day: &Squares, memory: Memory) {
        if self.slots.len() < day.len() {
            self.slots.resize(day.len(), (0.0, 0.0));
        }
        let kept = memory.kept_a_day();
        for (total, weight) in &mut self.slots {
            *total *= kept;
            *weight *= kept;
        }
        for ((total, weight), square) in self.slots.iter_mut().zip(day) {
            if let Some(square) = square {
                *total += square;
                *weight += 1.0;
            }
        }
    }

    fn slots(&self) -> Squares {
        let means = self.slots.iter();
        means
            .map(|(total, weight)| (*weight > 0.0).then(|| total / weight))
            .collect()
    }
}

fn miss(usual: &Squares, day: &Squares) -> Option<f64> {
    let known = usual.iter().zip(day).skip(OPENING_SLOTS);
    let known: Vec<(f64, f64)> = known.filter_map(|(said, real)| said.zip(*real)).collect();
    let said: f64 = known.iter().map(|(said, _)| said).sum();
    let real: f64 = known.iter().map(|(_, real)| real).sum();
    if real <= 0.0 || known.iter().any(|(said, _)| *said <= 0.0) {
        return None;
    }
    let misses = known.iter().map(|slot| {
        let share = slot.0 / said;
        slot.1 / real / share + share.ln()
    });
    Some(misses.sum::<f64>() / known.len() as f64)
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
struct Scored {
    days: usize,
    not_scored: usize,
    misses: [f64; Memory::TRIED.len()],
}

impl Scored {
    fn add(&mut self, misses: [Option<f64>; Memory::TRIED.len()]) {
        if misses.contains(&None) {
            self.not_scored += 1;
            return;
        }
        self.days += 1;
        for (sum, miss) in self.misses.iter_mut().zip(misses.into_iter().flatten()) {
            *sum += miss;
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct YearsMemory {
    pub year: i32,
    pub memory: Memory,
    pub days_scored: usize,
    pub days_not_scored: usize,
    pub mean_misses: Vec<(Memory, f64)>,
    pub averaging_opens: Option<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Memories {
    least: usize,
    days: Vec<DaySquares>,
    scored: Vec<Scored>,
}

impl Memories {
    pub fn of(days: Vec<DaySquares>, least: LeastDays) -> Self {
        let mut usual = Memory::TRIED.map(|_| Usual::default());
        let mut scored = vec![Scored::default()];
        for (before, day) in days.iter().enumerate() {
            let mut with = scored.last().copied().unwrap_or_default();
            if before >= least.scored {
                let misses = usual
                    .each_ref()
                    .map(|usual| miss(&usual.slots(), &day.slots));
                with.add(misses);
            }
            scored.push(with);
            for (usual, memory) in usual.iter_mut().zip(Memory::TRIED) {
                usual.learn(&day.slots, memory);
            }
        }
        Self {
            least: least.scored,
            days,
            scored,
        }
    }

    pub fn every_day_alike(self) -> Self {
        Self {
            least: usize::MAX,
            scored: vec![Scored::default(); self.scored.len()],
            days: self.days,
        }
    }

    pub fn of_the_year(&self, year: i32) -> Memory {
        let scored = self.scored[self.days_before(year)];
        let tried = Memory::TRIED.into_iter().zip(scored.misses);
        tried
            .filter(|_| scored.days >= self.least)
            .min_by(|(_, one), (_, other)| one.total_cmp(other))
            .map_or(Memory::AllAlike, |(memory, _)| memory)
    }

    pub fn each_year(&self) -> Vec<YearsMemory> {
        let held = self.days.first().zip(self.days.last());
        let years = held.map(|(first, last)| first.date.year()..=last.date.year());
        let named = years.into_iter().flatten().map(|year| {
            let days_before = self.days_before(year);
            let scored = self.scored[days_before];
            let tried = Memory::TRIED.into_iter().zip(scored.misses);
            YearsMemory {
                averaging_opens: self.averaging_opens(days_before, year),
                year,
                memory: self.of_the_year(year),
                days_scored: scored.days,
                days_not_scored: scored.not_scored,
                mean_misses: tried
                    .filter(|_| scored.days > 0)
                    .map(|(memory, sum)| (memory, sum / scored.days as f64))
                    .collect(),
            }
        });
        named.collect()
    }

    pub fn reshaped(&self, days_before: usize, year: i32, alike: Squares) -> Squares {
        let memory = self.of_the_year(year);
        if memory == Memory::AllAlike {
            return alike;
        }
        let days = self.days.iter().take(days_before);
        let learnt = Usual::of(days.map(|day| &day.slots), memory).slots();
        let sum = |slots: &Squares| slots.iter().flatten().sum::<f64>();
        let within = sum(&alike) / sum(&learnt);
        let slots = learnt.into_iter();
        slots.map(|slot| Some(slot? * within)).collect()
    }

    pub fn averaging_opens(&self, days_before: usize, year: i32) -> Option<Vec<f64>> {
        let days = self.days.iter().take(days_before);
        let minutes = days.map(|day| &day.averaging_opens);
        let minutes = Usual::of(minutes, self.of_the_year(year)).slots();
        let minutes: Vec<f64> = minutes.into_iter().collect::<Option<_>>()?;
        let whole: f64 = minutes.iter().sum();
        (whole > 0.0).then(|| minutes.iter().map(|minute| minute / whole).collect())
    }

    fn days_before(&self, year: i32) -> usize {
        self.days.partition_point(|day| day.date.year() < year)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/memory.rs"]
mod tests;
