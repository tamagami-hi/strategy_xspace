use crate::whatif::along::Told;
use crate::whatif::behind::{Behind, Run};
use crate::whatif::between::rule_after;
use crate::whatif::cloud::Columns;
use crate::whatif::errors::Dialled;
use crate::whatif::fades::{Fades, Stood, TILT, halves};
use crate::whatif::form::Way;
use crate::whatif::given::{Bend, Given};
use crate::whatif::growth::Growth;
use crate::whatif::halt::Halts;
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::price::{LONGEST, alone};
use crate::whatif::then::Then;
use crate::whatif::walk::Walk;
pub use each_day::{EachDay, each_day};
use ready::{Along, Ready, Stands};

mod different;
mod each_day;
pub mod night_smiles;
mod one_gap;
pub mod over_night;
mod ready;
mod slight;

const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dice {
    pub seed: u64,
    pub paths: usize,
    pub least_past_days: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunDrawn {
    pub run: Run,
    pub days: usize,
    pub taken: Vec<u32>,
    pub smile_days: usize,
    pub smiles: Vec<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Paths {
    pub from: usize,
    pub count: usize,
    pub runs: Vec<RunDrawn>,
    pub halted: usize,
    pub few_began_alike: bool,
    spot: Vec<f32>,
    height: Vec<f32>,
    grown: Vec<f32>,
    fades: Fades,
}

impl Paths {
    pub fn of(from: usize, count: usize, [spot, height, grown]: [Vec<f32>; 3]) -> Self {
        Self {
            from,
            count,
            runs: Vec::new(),
            halted: 0,
            few_began_alike: false,
            spot,
            height,
            grown,
            fades: Fades::default(),
        }
    }

    pub fn only(&self, wanted: &[usize]) -> Self {
        let of = |values: &Vec<f32>| {
            let columns = values.chunks(self.count);
            columns
                .flat_map(|column| wanted.iter().map(|path| column[*path]))
                .collect()
        };
        let columns = [&self.spot, &self.height, &self.grown].map(of);
        let runs = self.runs.iter().map(|drawn| RunDrawn {
            taken: wanted.iter().map(|path| drawn.taken[*path]).collect(),
            smiles: wanted.iter().map(|path| drawn.smiles[*path]).collect(),
            ..drawn.clone()
        });
        Self {
            runs: runs.collect(),
            fades: self.fades.only(wanted),
            ..Self::of(self.from, wanted.len(), columns)
        }
    }

    pub fn to_rank(&self) -> Self {
        let columns = [self.spot.clone(), Vec::new(), Vec::new()];
        Self {
            runs: self.runs.clone(),
            halted: self.halted,
            ..Self::of(self.from, self.count, columns)
        }
    }

    pub fn with_the_days_of(self, drawn: &Self) -> Self {
        Self {
            runs: drawn.runs.clone(),
            fades: drawn.fades.clone(),
            ..self
        }
    }

    pub fn spots(&self) -> Columns<'_> {
        Columns::of(self.count, &self.spot)
    }

    pub fn minutes(&self) -> usize {
        self.spot.len() / self.count
    }

    fn column<'a>(&self, of: &'a [f32], minute: usize) -> &'a [f32] {
        &of[minute * self.count..(minute + 1) * self.count]
    }

    pub fn spot(&self, minute: usize) -> &[f32] {
        self.column(&self.spot, minute)
    }

    pub fn without(&self, values: &[f32]) -> usize {
        let drawn = self.spot.iter().zip(values);
        let without = drawn.filter(|(spot, value)| !spot.is_nan() && value.is_nan());
        without.count()
    }

    pub fn first_halt(&self) -> Option<usize> {
        let halted = |minute: &usize| self.spot(*minute).iter().any(|spot| spot.is_nan());
        (0..self.minutes()).find(halted).map(|after| after - 1)
    }

    pub fn height(&self, minute: usize) -> &[f32] {
        self.column(&self.height, minute)
    }

    pub fn grown(&self, minute: usize) -> &[f32] {
        self.column(&self.grown, minute)
    }
}

pub fn today(known: &Known) -> Walk {
    let until = (known.date(), known.hours().open, known.second());
    let evening = Some(known.evening().vix);
    Walk::along(until, [known.index(), known.vix()], evening)
}

pub fn growth_of(
    known: &Known,
    behind: &Behind,
    dialled: &dyn Dialled,
    from: usize,
) -> Option<Option<Growth>> {
    let place = (behind.group(from), Way::Fall);
    let rule = rule_after(LONGEST, dialled, place, (known.evening().vix, 0.0));
    Some(alone(rule)?.bend)
}

fn fades(
    known: &Known,
    behind: &Behind,
    dialled: &dyn Dialled,
    (from, count, ready): (usize, usize, &[Ready]),
) -> Option<Fades> {
    let growth = growth_of(known, behind, dialled, from)?;
    let of = |days: &[Then]| -> Vec<Stood> {
        let days = days.iter();
        days.map(|then| behind.stood(then, growth.as_ref()))
            .collect()
    };
    let alike = of(behind.alike());
    let now = behind.stands_off(known.small(), from, growth.as_ref());
    let mut fades = Fades::new(halves(alike.iter()), now);
    for ready in ready {
        let run = (ready.run.from, ready.run.to, from);
        let lenders = behind.whose_smile(ready.run);
        let others = (!std::ptr::eq(lenders, behind.alike())).then(|| of(lenders));
        let stood = others.as_ref().unwrap_or(&alike);
        let lent = stood.iter().zip(&ready.whose_smile().lent);
        let lent = lent.map(|(stood, lent)| lent.as_ref().map(|_| stood));
        fades.add_run(run, lent, count);
    }
    Some(fades)
}

pub fn paths(
    known: &Known,
    behind: &Behind,
    dialled: &dyn Dialled,
    dice: Dice,
) -> Result<Paths, NotKnown> {
    let day = |ready: &Ready, along: &Along<'_>| Some(ready.days(behind, dice.seed, along));
    along(
        (known, behind, dialled),
        (dice.paths, dice.least_past_days),
        Swap::default(),
        day,
    )
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Swap<'a> {
    pub index: Option<&'a [f32]>,
    pub by_the_rule: bool,
    pub any_morning: bool,
    pub bend: Option<Bend<'a>>,
}

pub fn swapped(
    around: (&Known, &Behind, &dyn Dialled),
    drawn: &Paths,
    swap: Swap<'_>,
) -> Result<Paths, NotKnown> {
    let every: Vec<usize> = (0..drawn.count).collect();
    along(around, (drawn.count, 1), swap, as_drawn(drawn, &every))
}

pub fn onward(
    known: &Known,
    behind: &Behind,
    dialled: &dyn Dialled,
    (drawn, wanted, least): (&Paths, &[usize], usize),
) -> Result<Paths, NotKnown> {
    let (around, day) = ((known, behind, dialled), as_drawn(drawn, wanted));
    along(around, (wanted.len(), least), Swap::default(), day)
}

pub fn bent(
    around: (&Known, &Behind, &dyn Dialled),
    drawn: &Paths,
    given: &Given,
) -> Result<Paths, NotKnown> {
    let swap = Swap {
        bend: Some(Bend { drawn, given }),
        ..Swap::default()
    };
    let day = as_drawn(drawn, &given.wanted);
    along(around, (given.wanted.len(), 1), swap, day)
}

fn as_drawn(drawn: &Paths, wanted: &[usize]) -> impl Fn(&Ready, &Along<'_>) -> Option<[usize; 2]> {
    move |ready, along| {
        let mut runs = drawn.runs.iter();
        let same = runs.find(|drawn| drawn.run.to == ready.run.to)?;
        let path = wanted[along.path as usize];
        Some([same.taken[path], same.smiles[path]].map(|day| day as usize))
    }
}

fn along(
    (known, behind, dialled): (&Known, &Behind, &dyn Dialled),
    (count, least): (usize, usize),
    swap: Swap<'_>,
    days: impl Fn(&Ready, &Along<'_>) -> Option<[usize; 2]>,
) -> Result<Paths, NotKnown> {
    if known.day() != behind.day() {
        return Err(NotKnown::AnotherDay);
    }
    let so_far = today(known);
    let from = so_far.last();
    let vix = known.india_vix().ok_or(NotKnown::NoVix)? / PERCENT;
    let (cut, close) = (known.cut(), behind.close());
    let evening = known.evening();
    let morning = behind.like_this_morning(&so_far, evening.index, vix);
    let morning = morning.filter(|_| !swap.any_morning);
    let stands = Stands {
        from,
        sized_at: None,
        vix,
        evening: evening.vix,
        morning: morning.as_deref(),
    };
    let (ready, few_alike) = Ready::every(behind, dialled, stands, least)?;
    let minutes = close - from + 1;
    let columns = [(); 3].map(|()| vec![f32::NAN; count * minutes]);
    let mut drawn = Paths::of(from, count, columns);
    let taken = |ready: &Ready| RunDrawn {
        run: ready.run,
        days: ready.index.days,
        taken: vec![0; count],
        smile_days: ready.whose_smile().days,
        smiles: vec![0; count],
    };
    drawn.runs = ready.iter().map(taken).collect();
    drawn.few_began_alike = few_alike;
    let stands = (from, count, &ready[..]);
    drawn.fades = fades(known, behind, dialled, stands).ok_or(NotKnown::NoRule)?;
    let mut logs = so_far.logs().to_vec();
    logs.resize(close + 1, 0.0);
    let start = known.cut().moment.index;
    let halts = Halts::of(known);
    'paths: for path in 0..count {
        let (mut vix, mut height, mut grown) = (vix, cut.height, 1.0);
        drawn.put((path, 0), (start, height, grown));
        let sized = behind.size(&logs[..=from], from, vix);
        let (mut kept, mut last) = (None, None);
        for (at, ready) in ready.iter().enumerate() {
            let run = ready.run;
            let so_far = Along {
                path: path as u32,
                logs: &logs[..=run.from],
                size: sized,
                last,
            };
            let taken = days(ready, &so_far).and_then(|[day, smile]| {
                let own = ready.whose_smile().lent[smile].as_ref()?;
                Some((day, ready.index.lent[day].as_ref()?, smile, own))
            });
            let Some((day, lent, smile, own)) = taken else {
                continue 'paths;
            };
            last = Some([lent.walk, own.walk]);
            drawn.runs[at].taken[path] = day as u32;
            drawn.runs[at].smiles[path] = smile as u32;
            let lender = &behind.lenders(run)[day];
            let then = behind.walk(lender);
            let size = match behind.form.remembers {
                true => behind.size(&logs[..=run.from], run.from, vix),
                false => sized,
            };
            if behind.form.one_size && run.from == from {
                let rest = behind.of_the_rest(lender, from);
                kept = rest.map(|rest| sized * rest / lent.size);
            }
            let times = kept.map_or(size / lent.size, |kept| kept / lent.moved);
            let times = times * behind.livelier(run);
            let (stood, began, by) = (logs[run.from], height, grown);
            let off = drawn.fades.begin((at, path), smile)[TILT];
            let tilt = cut.tilt + if swap.by_the_rule { 0.0 } else { off };
            for minute in run.from + 1..=run.to {
                let step = then.logs()[minute] - then.logs()[minute - 1];
                logs[minute] = logs[minute - 1] + times * step;
                let bent = |bend: Bend<'_>| bend.level(path, minute - from);
                let told = swap.index.map(|index| f64::from(index[minute - from]));
                if let Some(level) = told.or_else(|| swap.bend.and_then(bent)) {
                    if level.is_nan() {
                        continue 'paths;
                    }
                    logs[minute] = logs[from] + (level / start).ln();
                }
                let place = minute - run.from - 1;
                let moved = (tilt, logs[minute] - stood);
                let own = match swap.by_the_rule {
                    true => 1.0,
                    false => f64::from(own.own[place]),
                };
                (height, grown) = Told::stands(&ready.told[place], (began, by), moved, own);
                let level = start * (logs[minute] - logs[from]).exp();
                drawn.put((path, minute - from), (level, height, grown));
                if halts.stop(level, known.minute() + (minute - from) as u16) {
                    drawn.halted += 1;
                    continue 'paths;
                }
            }
            vix *= lent.vix;
        }
    }
    if swap.by_the_rule {
        drawn.fades = Fades::default();
    }
    Ok(drawn)
}

impl Paths {
    fn put(&mut self, (path, minute): (usize, usize), (spot, height, grown): (f64, f64, f64)) {
        let at = minute * self.count + path;
        self.spot[at] = spot as f32;
        self.height[at] = height as f32;
        self.grown[at] = grown as f32;
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/paths.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/paths_size.rs"]
mod size_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/paths_onward.rs"]
mod onward_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/paths_every_day.rs"]
mod every_day_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/paths_like_smile.rs"]
mod like_smile_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/paths_like_morning.rs"]
mod like_morning_tests;
