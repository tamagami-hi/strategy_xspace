use super::{CandleReplayDay, NoCandleFutures};
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::candles::frame::Cell;
use crate::candles::names::Timeframe;
use crate::clock::sources::SourceDays;
use crate::exchange::INDIA_VIX;
use crate::live::candles::MinuteCells;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

const MILLIS: u64 = 1_000;
const CLOSES: [Column; 1] = [Column::Price(PriceField::Ltp)];
const NO_FILE_YET: &str = "a file of the running day";

impl CandleReplayDay {
    pub fn of_the_running_day(identity: ChainIdentity, minutes: &[&MinuteCells]) -> Self {
        let strikes = minutes.iter().flat_map(|minute| minute.strikes.iter());
        let axis: BTreeSet<i64> = strikes.copied().collect();
        let axis: Vec<i64> = axis.into_iter().collect();
        let (date, expiry) = (identity.date, identity.expiry_date);
        let name = identity.underlying.name();
        let stamps: Vec<(u64, u32)> = minutes.iter().map(|m| (m.ends * MILLIS, 0)).collect();
        let mut assembly = DayAssembly::new(identity, &CLOSES, stamps.into_iter(), &[&axis]);
        assembly.allocate();
        let mut legs: Vec<Cell> = Vec::with_capacity(minutes.len() * super::SIDES * axis.len());
        for (at, minute) in minutes.iter().enumerate() {
            assembly.set_spot(at, minute.spot.close());
            assembly.set_vix(at, minute.vix.close());
            for side in [Side::Call, Side::Put] {
                for (position, strike) in axis.iter().enumerate() {
                    let cell = minute.cell(side, *strike);
                    assembly.set_price(at, side, PriceField::Ltp, position, cell.close());
                    legs.push(cell);
                }
            }
        }
        Self {
            files: Vec::new(),
            timeframe: Timeframe::MINUTE,
            days: Arc::new(SourceDays::new(date, Some(assembly.finish()), Vec::new())),
            spot: minutes.iter().map(|minute| minute.spot).collect(),
            vix: minutes.iter().map(|minute| minute.vix).collect(),
            legs,
            width: axis.len(),
            expiry: Some(expiry),
            spot_symbol: name.to_string(),
            vix_symbol: Some(INDIA_VIX.to_string()),
            refused: BTreeMap::new(),
            futures: Err(NoCandleFutures::NoFile {
                file: NO_FILE_YET.to_string(),
            }),
            scale: Ok(None),
        }
    }
}
