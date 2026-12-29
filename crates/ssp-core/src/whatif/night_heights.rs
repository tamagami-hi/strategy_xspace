use crate::whatif::fades::TILT;
use crate::whatif::form::Way;
use crate::whatif::judging::Start;
use crate::whatif::luck::{Stands, miss};
use crate::whatif::paths::Paths;
use crate::whatif::paths::night_smiles::{Evening, HeightForm, NightMoved, NightSmiles};
use crate::whatif::paths::over_night::{DayOn, OPENS, Tomorrow};
use crate::whatif::played::PlayedDay;
use time::Date;

pub const MORNINGS: [(&str, usize); 2] = [("09:20", OPENS), ("09:45", 30)];
pub const HEIGHT_FORMS: usize = HeightForm::ALL.len();

pub type AtMornings<T> = [T; MORNINGS.len()];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeightStands {
    pub stands: AtMornings<Stands>,
    pub miss: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeightSeen {
    pub ways: AtMornings<Way>,
    pub changed: AtMornings<f64>,
    pub answers: Option<[f64; Way::ALL.len()]>,
    pub lenders: usize,
    pub seen: Vec<[Option<HeightStands>; HEIGHT_FORMS]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RealHeights {
    evening: Evening,
    moved: AtMornings<f64>,
    changed: AtMornings<f64>,
}

impl RealHeights {
    pub fn of<D: PlayedDay>(
        start: &Start<'_, D>,
        next: Date,
        (tomorrow, vix, moved): (&Tomorrow, f64, AtMornings<f64>),
    ) -> Result<Self, &'static str> {
        let (table, today) = (start.read.table(), start.behind);
        let evening = table.day(start.known.date()).ok_or("today_not_held")?;
        let morning = table.day(next).ok_or("next_day_not_held")?;
        let close = today.close();
        let smile = evening.smile(evening.minutes().start + close as u16);
        let smile = smile.ok_or("no_smile_in_the_evening")?;
        let height = smile.height_left / today.left(close).sqrt();
        let mut changed = [0.0; MORNINGS.len()];
        for (changed, (_, at)) in changed.iter_mut().zip(MORNINGS) {
            let smile = morning.smile(morning.minutes().start + at as u16);
            let smile = smile.ok_or("no_smile_in_the_morning")?;
            *changed = (smile.height_left / tomorrow.behind.left(at).sqrt() / height).ln();
        }
        let evening = Evening {
            height,
            tilt: smile.tilt,
            vix,
        };
        Ok(Self {
            evening,
            moved,
            changed,
        })
    }
}

pub struct HeightNight<'a> {
    pub smiles: NightSmiles<'a>,
    pub real: RealHeights,
    pub usual: f64,
    pub tilt: f64,
}

impl HeightNight<'_> {
    fn moved(&self, by: f64, vix: f64) -> NightMoved {
        NightMoved {
            by,
            usual: by / (vix * self.usual),
        }
    }

    fn along(
        &self,
        (drawn, on, tomorrow): (&Paths, &DayOn, &Tomorrow),
        (form, seed, path): (HeightForm, u64, usize),
    ) -> Option<AtMornings<(Way, f64)>> {
        let last = drawn.minutes() - 1;
        let (vix, tilt) = (on.vix[path], self.tilt + drawn.small(path, last)[TILT]);
        let height = f64::from(drawn.height(last)[path]);
        let evening = Evening { height, tilt, vix };
        let night = self.moved(on.night[path], vix);
        let first = self
            .smiles
            .changed(form, (seed, path as u32), (evening, night))?;
        let steady = MORNINGS[1].1;
        let [opened, stood] = [0, steady - OPENS].map(|at| f64::from(on.lines.spot(at)[path]));
        let since = (stood / opened).ln();
        let opens = (height * first.exp(), tilt);
        let later = tomorrow.morning(on.smiles[path], opens, (steady, since))?;
        let ways = [night.by, night.by + since].map(|moved| Way::of(0.0, moved));
        let second = (later / height).ln();
        second
            .is_finite()
            .then_some([(ways[0], first), (ways[1], second)])
    }

    fn of_a_form(
        &self,
        on: (&Paths, &DayOn, &Tomorrow),
        (form, seed): (HeightForm, u64),
    ) -> Option<HeightStands> {
        let RealHeights {
            evening,
            moved,
            changed,
        } = self.real;
        let paths = 0..on.0.count;
        let along: Vec<AtMornings<(Way, f64)>> = paths
            .clone()
            .filter_map(|path| self.along(on, (form, seed, path)))
            .collect();
        let stands = std::array::from_fn(|at| {
            let way = Way::of(0.0, moved[at]);
            let its = along.iter().filter(|path| path[at].0 == way);
            Stands::among(its.map(|path| path[at].1), changed[at])
        });
        let night = (evening, self.moved(moved[0], evening.vix));
        let told = paths.filter_map(|path| self.smiles.changed(form, (seed, path as u32), night));
        let mut told: Vec<f64> = told.collect();
        (told.len() > 1).then(|| HeightStands {
            stands,
            miss: miss(&mut told, changed[0]),
        })
    }

    pub fn seen(
        &self,
        on: (&Paths, &DayOn, &Tomorrow),
        seed: u64,
    ) -> [Option<HeightStands>; HEIGHT_FORMS] {
        HeightForm::ALL.map(|form| self.of_a_form(on, (form, seed)))
    }

    pub fn told(self, seen: Vec<[Option<HeightStands>; HEIGHT_FORMS]>) -> HeightSeen {
        HeightSeen {
            ways: self.real.moved.map(|moved| Way::of(0.0, moved)),
            changed: self.real.changed,
            answers: self.smiles.answers,
            lenders: self.smiles.nights,
            seen,
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/night_heights.rs"]
mod tests;
