use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::candles::chain::ChainFrame;
use crate::candles::path::{POINTS, PathOrder, price_at};
use crate::candles::read::ChainDay;

pub const PATH_COLUMNS: [Column; 1] = [Column::Price(PriceField::Ltp)];
pub const POINT_SECONDS: u64 = 15;
const MILLIS: u64 = 1_000;

pub fn path_columns(day: &ChainDay, underlying: Underlying, order: PathOrder) -> DayColumns {
    let frames = &day.reading.frames;
    let identity = ChainIdentity {
        underlying,
        date: day.place.date,
        expiry_date: day.header.expiry_date,
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: day.reading.refused_frames(),
    };
    let axis = frames
        .first()
        .map(|frame| frame.strikes.clone())
        .unwrap_or_default();
    let stamps = frames
        .iter()
        .flat_map(|frame| point_stamps(frame.timestamp_ms))
        .map(|stamp| (stamp, 0));
    let mut assembly = DayAssembly::new(identity, &PATH_COLUMNS, stamps, &[&axis]);
    assembly.allocate();
    for (minute, frame) in frames.iter().enumerate() {
        walk_minute(&mut assembly, minute * POINTS, frame, order);
    }
    assembly.finish()
}

fn point_stamps(start_ms: u64) -> impl Iterator<Item = u64> {
    (1..=POINTS as u64).map(move |point| start_ms + point * POINT_SECONDS * MILLIS)
}

fn walk_minute(assembly: &mut DayAssembly, first: usize, frame: &ChainFrame, order: PathOrder) {
    let walk = order.walk(&frame.spot);
    let vix_walk = order.walk(&frame.vix);
    for (point, at) in (first..first + POINTS).enumerate() {
        assembly.set_spot(at, walk[point].and_then(|p| p.price(&frame.spot)));
        assembly.set_vix(at, vix_walk[point].and_then(|p| p.price(&frame.vix)));
        for (side, cells) in [(Side::Call, &frame.calls), (Side::Put, &frame.puts)] {
            for (position, cell) in cells.iter().enumerate() {
                let price = price_at(cell, walk[point], side);
                assembly.set_price(at, side, PriceField::Ltp, position, price);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/path_day.rs"]
mod tests;
