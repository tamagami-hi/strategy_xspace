use crate::whatif::alike::{COUNTS_FROM, weight};
use crate::whatif::along::Told;
use crate::whatif::behind::{Behind, Lent, Run};
use crate::whatif::dice::{Weights, day_of, like_day_of};
use crate::whatif::errors::Dialled;
use crate::whatif::form::Way;
use crate::whatif::known::NotKnown;
use crate::whatif::like::{Like, LikeARun};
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
    like_smile: Option<LikeARun>,
}

#[derive(Clone, Copy)]
pub(super) struct Stands<'a> {
    pub from: usize,
    pub sized_at: Option<usize>,
    pub vix: f64,
    pub evening: f64,
    pub morning: Option<&'a [f64]>,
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
        morning: Option<&[f64]>,
    ) -> Result<Self, NotKnown> {
        let lent: Vec<Option<Lent>> = lenders.iter().map(lent).collect();
        let then = lenders.iter().zip(&lent);
        let weights = then.map(|(then, lent)| {
            let like = morning.map_or(1.0, |like| like[then.walk]);
            let then = behind.walk(then).vix(from).filter(|_| lent.is_some());
            then.map_or(0.0, |then| like * weight(vix, then))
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

    pub fn weights(&self) -> &[f64] {
        self.weights.shares()
    }

    pub fn same_as(&self, walk: usize) -> Option<usize> {
        let day = self.walks.binary_search(&walk).ok()?;
        self.lent[day].is_some().then_some(day)
    }
}

impl Ready {
    pub fn every(
        behind: &Behind,
        dialled: &dyn Dialled,
        stands: Stands<'_>,
        least: usize,
    ) -> Result<(Vec<Self>, bool), NotKnown> {
        let every = |morning| {
            let stands = Stands { morning, ..stands };
            let runs = behind.runs(stands.from).into_iter();
            let ready = runs.map(|run| Self::of(behind, dialled, stands, (run, least)));
            ready.collect::<Result<Vec<Self>, NotKnown>>()
        };
        match every(stands.morning) {
            Err(NotKnown::FewPastDays(_) | NotKnown::NoPastRun(_)) if stands.morning.is_some() => {
                Ok((every(None)?, true))
            }
            ready => Ok((ready?, false)),
        }
    }

    pub fn of(
        behind: &Behind,
        dialled: &dyn Dialled,
        Stands {
            from,
            sized_at,
            vix,
            evening,
            morning,
        }: Stands<'_>,
        (run, least): (Run, usize),
    ) -> Result<Self, NotKnown> {
        let sized_at = sized_at.unwrap_or(match behind.form.remembers {
            true => run.from,
            false => from,
        });
        let lends_its_size = behind.form.one_size && run.from == from;
        let lent = |then: &Then| {
            let lent = behind.lent(then, run, sized_at, dialled)?;
            let rest = lends_its_size.then(|| behind.of_the_rest(then, from));
            rest.is_none_or(|rest| rest.is_some()).then_some(lent)
        };
        let of = |lenders: &[Then], morning| {
            Lenders::of(behind, lenders, (from, vix, run), (least, lent), morning)
        };
        let lenders = behind.lenders(run);
        let index = of(lenders, morning)?;
        let tellers = behind.tellers(run);
        let smiles = tellers.map(|tellers| of(tellers, None)).transpose()?;
        let like_smile = tellers.zip(smiles.as_ref());
        let like_smile = like_smile.filter(|_| behind.form.like_smile);
        let like_smile = like_smile.map(|(tellers, smiles)| {
            let days = [(lenders, &index.lent[..]), (tellers, &smiles.lent[..])];
            LikeARun::of(behind, run, days)
        });
        Ok(Self {
            run,
            told: behind.told(run, dialled, evening).ok_or(NotKnown::NoRule)?,
            like: Like::at_a_join(behind, (from, run), lenders, &index.lent),
            index,
            smiles,
            like_smile,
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
            let stream = (seed, along.path, A_TELLER_S_DICE + place);
            if let Some(like) = &self.like_smile {
                return like_day_of(stream, &days.weights, |smile| like.apart(day, smile));
            }
            let same = kept.and_then(|[_, walk]| days.same_as(walk));
            same.unwrap_or_else(|| day_of(stream.0, stream.1, stream.2, &days.weights))
        });
        [day, teller.unwrap_or(day)]
    }
}
