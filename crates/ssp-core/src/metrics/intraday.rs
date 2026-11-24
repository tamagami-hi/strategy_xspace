use super::value::Metric;
use crate::costs::units::{NANO, ceil_div};
use crate::results::path::Stretch;
use crate::results::view::ViewDay;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FillCost {
    pub date: Date,
    pub ts: i64,
    pub nano: i128,
}

#[derive(Debug, Default)]
struct Walk {
    equity: i128,
    peak: i128,
    deepest: i128,
    seconds: u64,
}

impl Walk {
    fn along(&mut self, stretch: &Stretch, offset: i128) {
        let at = |paise: i64| i128::from(paise) * NANO + offset;
        let inside = i128::from(stretch.fall) * NANO;
        self.deepest = self.deepest.max(self.peak - at(stretch.low)).max(inside);
        self.peak = self.peak.max(at(stretch.high));
        self.seconds += stretch.seconds as u64;
    }

    fn close(&mut self, net: i64) {
        self.equity += i128::from(net) * NANO;
        self.deepest = self.deepest.max(self.peak - self.equity);
        self.peak = self.peak.max(self.equity);
    }

    fn day(&mut self, stretches: &[Stretch], costs: &[FillCost], before: i64, net: i64) {
        let start = self.equity - i128::from(before) * NANO;
        let mut upcoming = costs.iter().peekable();
        let mut spent = 0i128;
        for stretch in stretches {
            while let Some(cost) = upcoming.next_if(|cost| cost.ts <= stretch.from_ts) {
                spent += cost.nano;
            }
            self.along(stretch, start - spent);
        }
        self.close(net);
    }
}

pub(crate) fn of_day<'a, T>(rows: &mut &'a [T], date: Date, day: impl Fn(&T) -> Date) -> &'a [T] {
    let all: &'a [T] = rows;
    let (today, later) = all.split_at(all.partition_point(|row| day(row) <= date));
    *rows = later;
    today
}

pub fn intraday_max_drawdown(path: &[Stretch], days: &[ViewDay], costs: &[FillCost]) -> Metric {
    let mut walk = Walk::default();
    let (mut path, mut costs) = (path, costs);
    let mut before = 0i64;
    let mut known = true;
    for view in days {
        let date = view.day.date;
        let stretches = of_day(&mut path, date, |stretch| stretch.date);
        let spent = of_day(&mut costs, date, |cost| cost.date);
        if view.kept {
            let walked = view.day.trades == 0 || !stretches.is_empty();
            known &= walked && view.day.net_pnl.is_some();
            walk.day(stretches, spent, before, view.day.net_pnl.unwrap_or(0));
        }
        before = stretches.last().map_or(before, |stretch| stretch.last);
    }
    let depth = ceil_div(walk.deepest, NANO);
    let found = (known && walk.seconds > 0).then(|| i64::try_from(depth).ok());
    Metric::paise(found.flatten(), walk.seconds as usize)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/intraday.rs"]
mod tests;
