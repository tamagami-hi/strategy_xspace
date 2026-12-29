use crate::whatif::behind::{Behind, Lent, Run};
use crate::whatif::then::Then;
use crate::whatif::walk::FIRST_MOVE;

const HOUR: usize = 60;
const FEW_MINUTES: f64 = 30.0;
const MOST_HOURS: f64 = 3.0;
const STOOD_STILL: f64 = 0.02;
const WIDTHS: [f64; READ] = [0.15, 0.15, 0.5];
const READ: usize = 3;

pub(super) type SoFar = [f64; READ];

#[derive(Debug, Clone)]
pub struct Like {
    from: usize,
    at: usize,
    since: usize,
    widths: SoFar,
    days: Vec<Option<SoFar>>,
}

fn squares(logs: &[f64]) -> f64 {
    let steps = logs.windows(2).map(|two| two[1] - two[0]);
    steps.map(|step| step * step).sum()
}

impl Like {
    pub fn at_a_join(
        behind: &Behind,
        (from, run): (usize, Run),
        lenders: &[Then],
        lent: &[Option<Lent>],
    ) -> Option<Self> {
        let at = run.from;
        if !behind.form.like || at <= from {
            return None;
        }
        let since = at.saturating_sub(HOUR).max(from);
        let few = |minutes: usize| (FEW_MINUTES / minutes as f64).max(1.0).sqrt();
        let by = [few(at - since), few(at - from), few(at - since)];
        let mut like = Self {
            from,
            at,
            since,
            widths: std::array::from_fn(|of| WIDTHS[of] * by[of]),
            days: Vec::new(),
        };
        let of = |(then, lent): (&Then, &Option<Lent>)| {
            let (walk, size) = (behind.walk(then), lent.as_ref()?.size);
            let whole = walk.holds(from, at);
            whole.then(|| like.so_far(behind, walk.logs(), size))
        };
        like.days = lenders.iter().zip(lent).map(of).collect();
        Some(like)
    }

    pub fn so_far(&self, behind: &Behind, logs: &[f64], size: f64) -> SoFar {
        let expected = |from: usize| behind.usual(size, (from, self.at));
        let came = |from: usize| {
            let came = squares(&logs[from..=self.at]).sqrt() / expected(from);
            came.max(STOOD_STILL).ln()
        };
        let moved = (logs[self.at] - logs[self.since]) / expected(self.since);
        [
            came(self.since),
            came(self.from),
            moved.clamp(-MOST_HOURS, MOST_HOURS),
        ]
    }

    pub fn apart(&self, path: &SoFar, day: usize) -> f64 {
        let then = self.days[day].as_ref();
        then.map_or(f64::INFINITY, |then| between(path, then, self.widths))
    }
}

fn between(now: &SoFar, then: &SoFar, widths: SoFar) -> f64 {
    let each = now.iter().zip(then).zip(widths);
    each.map(|((now, then), width)| ((now - then) / width).powi(2))
        .sum()
}

pub(super) fn of_a_whole_day(behind: &Behind, logs: &[f64], vix: f64) -> SoFar {
    let (from, at) = (FIRST_MOVE - 1, logs.len() - 1);
    let day = Like {
        from,
        at,
        since: at.saturating_sub(HOUR).max(from),
        widths: WIDTHS,
        days: Vec::new(),
    };
    day.so_far(behind, logs, vix)
}

pub(super) fn moves_apart(now: f64, then: f64) -> f64 {
    let [now, then] = [now, then].map(|moved| moved.clamp(-MOST_HOURS, MOST_HOURS));
    ((now - then) / WIDTHS[READ - 1]).powi(2)
}

pub(super) fn days_apart(now: &SoFar, then: &SoFar) -> f64 {
    between(now, then, WIDTHS)
}

type OfARun = [f64; 2];

#[derive(Debug, Clone)]
pub struct LikeARun {
    widths: OfARun,
    index: Vec<Option<OfARun>>,
    smiles: Vec<Option<OfARun>>,
}

impl LikeARun {
    pub fn of(behind: &Behind, run: Run, [index, smiles]: [(&[Then], &[Option<Lent>]); 2]) -> Self {
        let by = (FEW_MINUTES / (run.to - run.from) as f64).max(1.0).sqrt();
        let went = |(then, lent): (&Then, &Option<Lent>)| {
            let (logs, lent) = (behind.walk(then).logs(), lent.as_ref()?);
            let usual = behind.usual(lent.size, (run.from, run.to));
            let moved = (logs[run.to] - logs[run.from]) / usual;
            Some([
                (lent.moved / lent.size).max(STOOD_STILL).ln(),
                moved.clamp(-MOST_HOURS, MOST_HOURS),
            ])
        };
        let each =
            |(days, lent): (&[Then], &[Option<Lent>])| days.iter().zip(lent).map(went).collect();
        Self {
            widths: [WIDTHS[0] * by, WIDTHS[READ - 1] * by],
            index: each(index),
            smiles: each(smiles),
        }
    }

    pub fn apart(&self, index: usize, smile: usize) -> f64 {
        let Some((now, then)) = self.index[index].zip(self.smiles[smile]) else {
            return f64::INFINITY;
        };
        let each = now.iter().zip(then).zip(self.widths);
        each.map(|((now, then), width)| ((now - then) / width).powi(2))
            .sum()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/like.rs"]
pub(crate) mod tests;
