use crate::costs::units::NANO;
use crate::metrics::intraday::{FillCost, of_day};
use crate::results::equity::EquityPoint;
use crate::results::view::ViewDay;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViewPoint {
    pub point: EquityPoint,
    pub equity: Option<i64>,
}

pub fn moves_prices(days: &[ViewDay]) -> bool {
    days.iter()
        .filter(|view| view.kept)
        .any(|view| view.pct_slippage.is_some_and(|cost| cost != 0))
}

pub fn view_curve(points: &[EquityPoint], days: &[ViewDay], costs: &[FillCost]) -> Vec<ViewPoint> {
    let (mut points, mut costs) = (points, costs);
    let mut curve = Vec::with_capacity(points.len());
    let mut sum = Some(0i64);
    let mut before = 0i64;
    for view in days {
        let date = view.day.date;
        let today = of_day(&mut points, date, |point| point.date);
        let spent = of_day(&mut costs, date, |cost| cost.date);
        if view.kept {
            let after = sum
                .zip(view.day.net_pnl)
                .and_then(|(sum, net)| sum.checked_add(net));
            let start = sum.filter(|_| after.is_some()).map(|sum| sum - before);
            curve.extend(drawn(today, spent, start, after));
            sum = after;
        }
        before = today.last().map_or(before, |point| point.equity);
    }
    curve
}

fn drawn<'a>(
    today: &'a [EquityPoint],
    costs: &'a [FillCost],
    start: Option<i64>,
    after: Option<i64>,
) -> impl Iterator<Item = ViewPoint> + 'a {
    let last = today.len().saturating_sub(1);
    let mut upcoming = costs.iter().peekable();
    let mut spent = 0i128;
    today.iter().enumerate().map(move |(position, point)| {
        while let Some(cost) = upcoming.next_if(|cost| cost.ts <= point.ts) {
            spent += cost.nano;
        }
        let equity = match position == last {
            true => after,
            false => start.and_then(|start| net_of(start, point.equity, spent)),
        };
        ViewPoint {
            point: *point,
            equity,
        }
    })
}

fn net_of(start: i64, equity: i64, spent: i128) -> Option<i64> {
    let nano = (i128::from(start) + i128::from(equity)) * NANO - spent;
    i64::try_from(nano.div_euclid(NANO)).ok()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/curve.rs"]
mod tests;
