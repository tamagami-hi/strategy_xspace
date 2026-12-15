use super::book::Sim;
use super::order::Order;
use super::quote::{Instrument, Quotes, spot_read};
use crate::archive::chain::columns::Side as ChainSide;
use crate::candles::path::{Point, Together, spot_of};
use crate::candles::path_day::FrameGrid;
use crate::results::fills::Side;
use crate::results::trades::OptionType;
use crate::view::{Holds, View};
use serde_json::json;

pub const LEGS_TOGETHER: &str = "legs_together";
const JOINED: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BookLeg<'a> {
    pub instrument: &'a Instrument,
    pub read_as: Side,
    pub quantity: i64,
}

pub(super) fn spot_side(instrument: &Instrument) -> ChainSide {
    match instrument.option_details() {
        Some((OptionType::Pe, _, _)) => ChainSide::Put,
        _ => ChainSide::Call,
    }
}

fn adverse_grid<D: Holds>(view: &View<'_, D>) -> Option<FrameGrid> {
    view.walked()
        .filter(|walked| walked.path.is_adverse())
        .map(|walked| walked.grid)
}

fn extreme_at(grid: FrameGrid, second: u64) -> Option<usize> {
    grid.point_of(second)
        .filter(|point| spot_of(Point::Low, *point).is_some())
}

pub(super) fn together_spot<D: Holds>(view: &View<'_, D>, second: u64) -> Option<Point> {
    let grid = adverse_grid(view)?;
    view.together()
        .spot_at(grid.start_of(second), grid.point_of(second)?)
}

pub fn together_at<D: Holds>(view: &View<'_, D>, book: &[BookLeg<'_>], second: u64) -> Together {
    let held = view.together();
    let Some(grid) = adverse_grid(view) else {
        return held;
    };
    let Some(point) = extreme_at(grid, second) else {
        return held;
    };
    let start = grid.start_of(second);
    let kept = held.minute.filter(|(chosen, _)| *chosen == start);
    let minute = kept.or_else(|| Some((start, worse_first(view, book, second, point)?)));
    Together {
        minute,
        joined: book.len() >= JOINED,
    }
}

fn signed(read_as: Side) -> i128 {
    match read_as {
        Side::Buy => 1,
        Side::Sell => -1,
    }
}

fn worse_first<D: Holds>(
    view: &View<'_, D>,
    book: &[BookLeg<'_>],
    second: u64,
    point: usize,
) -> Option<Point> {
    let mut values: Option<(i128, i128)> = None;
    for leg in book {
        let read = |spot| spot_read(view, leg.instrument, second, spot)?.ltp;
        let (Some(high), Some(low)) = (read(Point::High), read(Point::Low)) else {
            continue;
        };
        let worth = |price: i64| i128::from(price) * i128::from(leg.quantity) * signed(leg.read_as);
        let (at_high, at_low) = values.unwrap_or((0, 0));
        values = Some((at_high + worth(high), at_low + worth(low)));
    }
    let (at_high, at_low) = values?;
    let worse = match at_high < at_low {
        true => Point::High,
        false => Point::Low,
    };
    spot_of(worse, point)
}

pub fn walk_together<D: Holds>(view: &mut View<'_, D>, sim: &Sim<'_>, second: u64) {
    let walks = adverse_grid(view).and_then(|grid| extreme_at(grid, second));
    if walks.is_some() {
        let together = together_at(view, &sim.book(), second);
        view.set_together(together);
    }
}

impl Sim<'_> {
    pub fn book(&self) -> Vec<BookLeg<'_>> {
        let held = self.open.iter().map(|position| BookLeg {
            instrument: &position.instrument,
            read_as: position.side,
            quantity: position.quantity,
        });
        let waiting = self
            .pending
            .iter()
            .filter(|waiting| waiting.opens)
            .map(|waiting| BookLeg {
                instrument: &waiting.order.instrument,
                read_as: waiting.held(),
                quantity: waiting.order.quantity(),
            });
        held.chain(waiting).collect()
    }

    pub(super) fn note_together(&mut self, quotes: &impl Quotes, now: u64, order: &Order) {
        if let Some(spot) = quotes.walked_spot(now) {
            let detail = json!({ "spot": spot.name() });
            self.event(now, LEGS_TOGETHER, Some(order), detail);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/together.rs"]
mod tests;
