use crate::whatif::along::Told;
use crate::whatif::behind::{Behind, Run, runs};
use crate::whatif::errors::Dialled;
use crate::whatif::fades::{SMALL, TILT};
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::paths::{Paths, RunDrawn, today};

pub struct Follows<'a> {
    pub known: &'a Known,
    pub behind: &'a Behind,
    pub dialled: &'a dyn Dialled,
}

impl Follows<'_> {
    pub fn along(&self, moved: &[f64], drawn: Option<&Paths>) -> Result<Paths, NotKnown> {
        let (cut, vix) = (self.known.cut(), self.known.evening().vix);
        let (from, start) = (today(self.known).last(), cut.moment.index);
        let mut columns = [start, cut.height, 1.0].map(|value| vec![value as f32]);
        let (mut height, mut grown, mut last) = (cut.height, 1.0, 0.0);
        let runs = runs(from, self.behind.close(), self.behind.form.run);
        for (at, run) in runs.into_iter().enumerate() {
            let told = self.behind.told(run, self.dialled, vix);
            let told = told.ok_or(NotKnown::NoRule)?;
            let taken = drawn.and_then(|drawn| drawn.runs.get(at));
            let own = taken.and_then(|taken| self.own_part(taken, run));
            let small = drawn.map_or([0.0; SMALL], |drawn| drawn.small(0, run.from - from));
            let tilt = cut.tilt + small[TILT];
            let (began, stood) = ((height, grown), last);
            for (place, told) in told.iter().enumerate() {
                let now = moved[run.from - from + place + 1];
                last = if now.is_nan() { last } else { now };
                let own = own.as_ref().map_or(1.0, |own| f64::from(own[place]));
                (height, grown) = Told::stands(told, began, (tilt, last - stood), own);
                let stands = match now.is_nan() {
                    true => [f64::NAN; 3],
                    false => [start * now.exp(), height, grown],
                };
                for (column, value) in columns.iter_mut().zip(stands) {
                    column.push(value as f32);
                }
            }
        }
        let line = Paths::of(from, 1, columns);
        Ok(match drawn {
            Some(drawn) => line.with_the_days_of(drawn),
            None => line,
        })
    }

    fn own_part(&self, drawn: &RunDrawn, run: Run) -> Option<Vec<f32>> {
        let then = &self.behind.alike()[drawn.taken[0] as usize];
        Some(self.behind.lent(then, run, run.from, self.dialled)?.own)
    }
}
