use crate::whatif::alike::weight;
use crate::whatif::along::Told;
use crate::whatif::behind::Behind;
use crate::whatif::dice::{Weights, day_of, like_day_of};
use crate::whatif::errors::Dialled;
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::like::{SoFar, days_apart, of_a_whole_day};
use crate::whatif::past_day::NightKind;
use crate::whatif::paths::ready::{Along, Ready, Stands};
use crate::whatif::paths::{Paths, today};
use crate::whatif::walk::FIRST_MOVE;
use time::Date;

pub const OPENS: usize = 5;
pub const KINDS: usize = NightKind::ALL.len();
const PERCENT: f64 = 100.0;
const LEAST_FOR_A_SIZE: usize = 10;
const A_NIGHT_S_DICE: usize = 20_000;
const ANOTHER_DAY_S_DICE: u64 = 0x9E37_79B9_7F4A_7C15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NightForm {
    Plain,
    Like,
    Kept,
}

impl NightForm {
    pub const ALL: [Self; 3] = [Self::Plain, Self::Like, Self::Kept];

    pub fn name(self) -> &'static str {
        match self {
            Self::Plain => "night_plain",
            Self::Like => "night_like",
            Self::Kept => "night_kept",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NightThen {
    pub evening: Date,
    pub kind: NightKind,
    pub moved: f64,
    pub vix: f64,
    pub(in crate::whatif) next: usize,
    like: SoFar,
}

pub fn nights_before(behind: &Behind) -> Vec<NightThen> {
    let walks = behind.past_days();
    let of = |next: usize| {
        let (evening, morning) = (walks.day_before(next)?, &walks.days()[next]);
        let last = evening.last();
        let held = evening.holds(last, last) && morning.holds(OPENS, OPENS);
        let vix = morning.vix(0).filter(|_| held && last > FIRST_MOVE)?;
        Some(NightThen {
            evening: evening.date,
            kind: NightKind::between(evening.date, morning.date),
            moved: morning.logs()[OPENS] - evening.logs()[last],
            vix,
            next,
            like: of_a_whole_day(behind, evening.logs(), vix),
        })
    };
    (1..walks.days().len()).filter_map(of).collect()
}

pub fn usual_nights(all: &[NightThen]) -> [f64; KINDS] {
    NightKind::ALL.map(|kind| {
        let of = |kind: NightKind| all.iter().filter(move |night| night.kind == kind);
        let few = of(kind).count() < LEAST_FOR_A_SIZE;
        mean_square(of(if few { NightKind::Weekend } else { kind })).sqrt()
    })
}

fn mean_square<'a>(nights: impl Iterator<Item = &'a NightThen>) -> f64 {
    let squares = nights.map(|night| (night.moved / night.vix).powi(2));
    let (sum, count) = squares.fold((0.0, 0.0), |(sum, count), one| (sum + one, count + 1.0));
    sum / count
}

pub struct Nights {
    pub kind: NightKind,
    pub lent_by: NightKind,
    pub times: f64,
    pub largest: Option<f64>,
    pub nights: Vec<NightThen>,
    weights: Weights,
}

impl Nights {
    pub fn of(all: &[NightThen], kind: NightKind, vix: f64, least: usize) -> Option<Self> {
        let of = |kind: NightKind| all.iter().filter(move |night| night.kind == kind);
        let count = of(kind).count();
        let lent_by = if count < least {
            NightKind::Weekend
        } else {
            kind
        };
        let times = match lent_by == kind || count < LEAST_FOR_A_SIZE {
            true => 1.0,
            false => (mean_square(of(kind)) / mean_square(of(lent_by))).sqrt(),
        };
        let nights: Vec<NightThen> = of(lent_by).copied().collect();
        let weights: Vec<f64> = nights.iter().map(|then| weight(vix, then.vix)).collect();
        Some(Self {
            kind,
            lent_by,
            times,
            largest: of(kind)
                .map(|then| (then.moved / then.vix).abs())
                .reduce(f64::max),
            weights: Weights::of(&weights)?,
            nights,
        })
    }
}

pub struct Tomorrow {
    pub behind: Behind,
    ready: Vec<Ready>,
}

impl Tomorrow {
    pub fn of(
        behind: Behind,
        known: &Known,
        dialled: &dyn Dialled,
        least: usize,
    ) -> Result<Self, NotKnown> {
        let vix = known.india_vix().ok_or(NotKnown::NoVix)? / PERCENT;
        let stands = Stands {
            from: OPENS,
            sized_at: Some(FIRST_MOVE - 1),
            vix,
            evening: known.india_vix().ok_or(NotKnown::NoVix)?,
            morning: None,
        };
        let runs = behind.runs(OPENS).into_iter();
        let ready = runs.map(|run| Ready::of(&behind, dialled, stands, (run, least)));
        Ok(Self {
            ready: ready.collect::<Result<Vec<Ready>, NotKnown>>()?,
            behind,
        })
    }

    pub fn morning(
        &self,
        smile: u32,
        stood: (f64, f64),
        (minute, moved): (usize, f64),
    ) -> Option<f64> {
        let ready = self.ready.first().filter(|ready| ready.run.to >= minute)?;
        let place = minute.checked_sub(ready.run.from + 1)?;
        let lent = ready.whose_smile().lent[smile as usize].as_ref()?;
        let own = f64::from(lent.own[place]);
        let (height, tilt) = stood;
        let (height, _) = Told::stands(&ready.told[place], (height, 1.0), (tilt, moved), own);
        Some(height)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DayOn {
    pub night: Vec<f64>,
    pub taken: Vec<u32>,
    pub smiles: Vec<u32>,
    pub vix: Vec<f64>,
    pub lines: Paths,
}

struct Evening {
    logs: Vec<f64>,
    vix: f64,
}

fn evening(
    (known, behind, drawn): (&Known, &Behind, &Paths),
    so_far: &[f64],
    path: usize,
) -> Option<Evening> {
    let line = drawn.spots().path(path);
    let start = f64::from(line[0]).ln() - so_far.last()?;
    let mut logs = so_far.to_vec();
    logs.extend(line[1..].iter().map(|level| f64::from(*level).ln() - start));
    let mut vix = known.india_vix()? / PERCENT;
    for drawn in &drawn.runs {
        let then = &behind.lenders(drawn.run)[drawn.taken[path] as usize];
        let walk = behind.walk(then);
        vix *= walk.vix(drawn.run.to)? / walk.vix(drawn.run.from)?;
    }
    let whole = logs.last().is_some_and(|last| !last.is_nan());
    whole.then_some(Evening { logs, vix })
}

pub fn over_night(
    (known, behind, drawn): (&Known, &Behind, &Paths),
    (tomorrow, nights): (&Tomorrow, &Nights),
    (form, seed): (NightForm, u64),
) -> DayOn {
    let (so_far, next) = (today(known), &tomorrow.behind);
    let (count, minutes) = (drawn.count, next.close() - OPENS + 1);
    let mut spot = vec![f32::NAN; count * minutes];
    let (mut night, mut vix) = (vec![f64::NAN; count], vec![f64::NAN; count]);
    let (mut taken, mut smiles) = (vec![0; count], vec![0; count]);
    for path in 0..count {
        let Some(evening) = evening((known, behind, drawn), so_far.logs(), path) else {
            continue;
        };
        let stream = (seed, path as u32, A_NIGHT_S_DICE);
        let one = match form {
            NightForm::Plain => day_of(stream.0, stream.1, stream.2, &nights.weights),
            NightForm::Like | NightForm::Kept => {
                let like = of_a_whole_day(behind, &evening.logs, evening.vix);
                let apart = |night: usize| days_apart(&like, &nights.nights[night].like);
                like_day_of(stream, &nights.weights, apart)
            }
        };
        let then = &nights.nights[one];
        let moved = nights.times * then.moved / then.vix * evening.vix;
        (night[path], vix[path], taken[path]) = (moved, evening.vix, one as u32);
        let close = f64::from(drawn.spot(drawn.minutes() - 1)[path]);
        let mut logs = vec![close.ln() + moved; next.close() + 1];
        let size = next.size_at_the_open(evening.vix, next.lately_after(&evening.logs));
        let mut last = None;
        for ready in &tomorrow.ready {
            let run = ready.run;
            let along = Along {
                path: path as u32,
                logs: &logs[..=run.from],
                size,
                last,
            };
            let kept = (form == NightForm::Kept).then_some(then.next);
            let same = kept.and_then(|walk| ready.index.same_as(walk));
            let [drawn, smile] = ready.days(next, seed ^ ANOTHER_DAY_S_DICE, &along);
            let day = same.unwrap_or(drawn);
            if run.from == OPENS {
                smiles[path] = smile as u32;
            }
            let Some(lent) = &ready.index.lent[day] else {
                break;
            };
            last = Some([lent.walk; 2]);
            let walk = next.walk(&next.lenders(run)[day]).logs();
            let times = size / lent.size * next.livelier(run);
            for minute in run.from + 1..=run.to {
                logs[minute] = logs[minute - 1] + times * (walk[minute] - walk[minute - 1]);
            }
        }
        for (minute, level) in logs[OPENS..].iter().enumerate() {
            spot[minute * count + path] = level.exp() as f32;
        }
    }
    DayOn {
        night,
        taken,
        smiles,
        vix,
        lines: Paths::of(OPENS, count, [spot, Vec::new(), Vec::new()]),
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/whatif/paths_over_night.rs"]
pub(crate) mod tests;
