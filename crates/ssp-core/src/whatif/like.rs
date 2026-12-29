use crate::whatif::behind::{Behind, Lent, Run};
use crate::whatif::then::Then;

const HOUR: usize = 60;
const FEW_MINUTES: f64 = 30.0;
const MOST_HOURS: f64 = 3.0;
const STOOD_STILL: f64 = 0.02;
const WIDTHS: [f64; READ] = [0.15, 0.15, 0.5];
const READ: usize = 3;

type SoFar = [f64; READ];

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
        let Some(then) = &self.days[day] else {
            return f64::INFINITY;
        };
        let each = path.iter().zip(then).zip(self.widths);
        each.map(|((now, then), width)| ((now - then) / width).powi(2))
            .sum()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/like.rs"]
pub(crate) mod tests;
