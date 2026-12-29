use crate::whatif::alike::{COUNTS_FROM, weight};
use crate::whatif::along::Told;
use crate::whatif::behind::{Behind, Lent, Run};
use crate::whatif::dice::{Weights, day_of, like_day_of};
use crate::whatif::errors::Dialled;
use crate::whatif::form::Way;
use crate::whatif::known::NotKnown;
use crate::whatif::like::Like;
use crate::whatif::then::Then;

const A_TELLER_S_DICE: usize = 10_000;

pub(super) struct Lenders {
    pub days: usize,
    walks: Vec<usize>,
    pub lent: Vec<Option<Lent>>,
    weights: Weights,
}

pub(super) struct Ready {
    pub run: Run,
    pub told: Vec<[Told; Way::ALL.len()]>,
    pub index: Lenders,
    pub smiles: Option<Lenders>,
    like: Option<Like>,
}

pub(super) struct Along<'a> {
    pub path: u32,
    pub logs: &'a [f64],
    pub size: f64,
    pub last: Option<[usize; 2]>,
}

impl Lenders {
    fn of(
        behind: &Behind,
        lenders: &[Then],
        (from, vix, run): (usize, f64, Run),
        (least, lent): (usize, impl Fn(&Then) -> Option<Lent>),
    ) -> Result<Self, NotKnown> {
        let lent: Vec<Option<Lent>> = lenders.iter().map(lent).collect();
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
        Ok(Self {
            days,
            walks: lenders.iter().map(|then| then.walk).collect(),
            weights: Weights::of(&weights).ok_or(NotKnown::NoPastRun(run.from))?,
            lent,
        })
    }

    fn same_as(&self, walk: usize) -> Option<usize> {
        let day = self.walks.binary_search(&walk).ok()?;
        self.lent[day].is_some().then_some(day)
    }
}

impl Ready {
    pub fn of(
        behind: &Behind,
        dialled: &dyn Dialled,
        (from, vix, evening): (usize, f64, f64),
        (run, least): (Run, usize),
    ) -> Result<Self, NotKnown> {
        let sized_at = if behind.form.remembers {
            run.from
        } else {
            from
        };
        let lends_its_size = behind.form.one_size && run.from == from;
        let lent = |then: &Then| {
            let lent = behind.lent(then, run, sized_at, dialled)?;
            let rest = lends_its_size.then(|| behind.of_the_rest(then, from));
            rest.is_none_or(|rest| rest.is_some()).then_some(lent)
        };
        let of = |lenders: &[Then]| Lenders::of(behind, lenders, (from, vix, run), (least, lent));
        let lenders = behind.lenders(run);
        let index = of(lenders)?;
        let smiles = behind.tellers(run).map(of).transpose()?;
        Ok(Self {
            run,
            told: behind.told(run, dialled, evening).ok_or(NotKnown::NoRule)?,
            like: Like::at_a_join(behind, (from, run), lenders, &index.lent),
            index,
            smiles,
        })
    }

    pub fn whose_smile(&self) -> &Lenders {
        self.smiles.as_ref().unwrap_or(&self.index)
    }

    pub fn days(&self, behind: &Behind, seed: u64, along: &Along<'_>) -> [usize; 2] {
        let place = behind.dice_of(self.run);
        let kept = along.last.filter(|_| behind.form.whole);
        let same = kept.and_then(|[walk, _]| self.index.same_as(walk));
        let day = match (same, &self.like) {
            (Some(same), _) => same,
            (None, Some(like)) => {
                let so_far = like.so_far(behind, along.logs, along.size);
                let apart = |day: usize| like.apart(&so_far, day);
                like_day_of((seed, along.path, place), &self.index.weights, apart)
            }
            (None, None) => day_of(seed, along.path, place, &self.index.weights),
        };
        let teller = self.smiles.as_ref();
        let teller = teller.map(|days| {
            let same = kept.and_then(|[_, walk]| days.same_as(walk));
            let place = A_TELLER_S_DICE + place;
            same.unwrap_or_else(|| day_of(seed, along.path, place, &days.weights))
        });
        [day, teller.unwrap_or(day)]
    }
}
