use crate::whatif::alike::{COUNTS_FROM, weight};
use crate::whatif::along::Told;
use crate::whatif::behind::{Behind, Lent, Run};
use crate::whatif::between::rule_after;
use crate::whatif::cloud::Columns;
use crate::whatif::dice::{Weights, day_of};
use crate::whatif::errors::Dialled;
use crate::whatif::fades::{Fades, Small, Stood, TILT, halves};
use crate::whatif::form::Way;
use crate::whatif::growth::Growth;
use crate::whatif::halt::Halts;
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::price::{LONGEST, alone};
use crate::whatif::then::Then;
use crate::whatif::walk::Walk;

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
}

#[derive(Debug, Clone, PartialEq)]
pub struct Paths {
    pub from: usize,
    pub count: usize,
    pub runs: Vec<RunDrawn>,
    pub halted: usize,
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
            ..drawn.clone()
        });
        Self {
            runs: runs.collect(),
            fades: self.fades.only(wanted),
            ..Self::of(self.from, wanted.len(), columns)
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

    pub fn small(&self, path: usize, minute: usize) -> Small {
        self.fades.at(path, minute)
    }

    pub fn halve_after(&self) -> Small {
        self.fades.halves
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

struct Ready {
    run: Run,
    told: Vec<[Told; Way::ALL.len()]>,
    days: usize,
    weights: Weights,
    lent: Vec<Option<Lent>>,
}

fn ready(
    behind: &Behind,
    dialled: &dyn Dialled,
    (from, vix, evening): (usize, f64, f64),
    (run, least): (Run, usize),
) -> Result<Ready, NotKnown> {
    let sized_at = if behind.form.remembers {
        run.from
    } else {
        from
    };
    let lenders = behind.lenders(run);
    let lends_its_size = behind.form.one_size && run.from == from;
    let lent: Vec<Option<Lent>> = lenders
        .iter()
        .map(|then| {
            let lent = behind.lent(then, run, sized_at, dialled)?;
            let rest = lends_its_size.then(|| behind.of_the_rest(then, from));
            rest.is_none_or(|rest| rest.is_some()).then_some(lent)
        })
        .collect();
    let then = lenders.iter().zip(&lent);
    let weights = then.map(|(then, lent)| {
        let then = behind.walk(then).vix(from).filter(|_| lent.is_some());
        then.map_or(0.0, |then| weight(vix, then))
    });
    let weights: Vec<f64> = weights.collect();
    let count = |weight: &&f64| **weight >= COUNTS_FROM;
    let days = weights.iter().filter(count).count();
    if days < least {
        return Err(NotKnown::FewPastDays(days));
    }
    Ok(Ready {
        run,
        days,
        told: behind.told(run, dialled, evening).ok_or(NotKnown::NoRule)?,
        weights: Weights::of(&weights).ok_or(NotKnown::NoPastRun(run.from))?,
        lent,
    })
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
        let lenders = behind.lenders(ready.run);
        let others = (!std::ptr::eq(lenders, behind.alike())).then(|| of(lenders));
        let stood = others.as_ref().unwrap_or(&alike);
        let lent = stood.iter().zip(&ready.lent);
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
    let day = |path: usize, ready: &Ready| {
        let place = behind.dice_of(ready.run);
        Some(day_of(dice.seed, path as u32, place, &ready.weights))
    };
    along(
        (known, behind, dialled),
        (dice.paths, dice.least_past_days),
        day,
    )
}

pub fn onward(
    known: &Known,
    behind: &Behind,
    dialled: &dyn Dialled,
    (drawn, wanted, least): (&Paths, &[usize], usize),
) -> Result<Paths, NotKnown> {
    let day = |path: usize, ready: &Ready| {
        let mut runs = drawn.runs.iter();
        let same = runs.find(|drawn| drawn.run.to == ready.run.to)?;
        Some(same.taken[wanted[path]] as usize)
    };
    along((known, behind, dialled), (wanted.len(), least), day)
}

fn along(
    (known, behind, dialled): (&Known, &Behind, &dyn Dialled),
    (count, least): (usize, usize),
    day: impl Fn(usize, &Ready) -> Option<usize>,
) -> Result<Paths, NotKnown> {
    if known.day() != behind.day() {
        return Err(NotKnown::AnotherDay);
    }
    let so_far = today(known);
    let from = so_far.last();
    let vix = known.india_vix().ok_or(NotKnown::NoVix)? / PERCENT;
    let (cut, close) = (known.cut(), behind.close());
    let stands = (from, vix, known.evening().vix);
    let ready = behind
        .runs(from)
        .into_iter()
        .map(|run| ready(behind, dialled, stands, (run, least)))
        .collect::<Result<Vec<Ready>, NotKnown>>()?;
    let minutes = close - from + 1;
    let columns = [(); 3].map(|()| vec![f32::NAN; count * minutes]);
    let mut drawn = Paths::of(from, count, columns);
    let taken = |ready: &Ready| RunDrawn {
        run: ready.run,
        days: ready.days,
        taken: vec![0; count],
    };
    drawn.runs = ready.iter().map(taken).collect();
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
        let mut kept = None;
        for (at, ready) in ready.iter().enumerate() {
            let run = ready.run;
            let taken = day(path, ready);
            let lent = taken.and_then(|day| Some((day, ready.lent[day].as_ref()?)));
            let Some((day, lent)) = lent else {
                continue 'paths;
            };
            drawn.runs[at].taken[path] = day as u32;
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
            let tilt = cut.tilt + drawn.fades.begin((at, path), day)[TILT];
            for minute in run.from + 1..=run.to {
                let step = then.logs()[minute] - then.logs()[minute - 1];
                logs[minute] = logs[minute - 1] + times * step;
                let place = minute - run.from - 1;
                let moved = (tilt, logs[minute] - stood);
                let own = f64::from(lent.own[place]);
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
