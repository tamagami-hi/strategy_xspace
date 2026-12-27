use crate::archive::chain::columns::Side;
use crate::archive::chain::day::DayColumns;
use crate::live::day::DayOf;
use crate::live::rows::{Row, columns_of};
use crate::whatif::cut::Prices;
use crate::whatif::played::{rupees, strikes};
use crate::whatif::spot::MINUTE;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Recorder,
    Line,
}

#[derive(Debug)]
pub struct Minute {
    pub ends: u64,
    pub source: Source,
    pub opened: Option<i64>,
    pub index: Option<i64>,
    pub vix: Option<i64>,
    pub strikes: Arc<[i64]>,
    pub calls: Vec<Option<i64>>,
    pub puts: Vec<Option<i64>>,
    pub rows: Arc<DayColumns>,
}

impl Minute {
    pub fn of_rows(
        of: &DayOf,
        (ends, source): (u64, Source),
        rows: &[Row],
        before: Option<&Row>,
    ) -> Option<Self> {
        let last = rows.last()?;
        let is_first = ends == of.open + MINUTE;
        let before = before.filter(|row| row.second() + 2 * MINUTE >= ends);
        let traded = |side: Side| {
            let cells = last.strikes.iter().zip(last.side(side));
            cells
                .map(|(strike, cell)| {
                    let held = match is_first {
                        true => 0,
                        false => before?.cell(side, *strike)?.volume,
                    };
                    cell.last.filter(|_| cell.volume > held)
                })
                .collect()
        };
        Some(Self {
            ends,
            source,
            opened: rows.first().and_then(|row| row.spot).filter(|_| is_first),
            index: last.spot,
            vix: last.vix,
            calls: traded(Side::Call),
            puts: traded(Side::Put),
            strikes: Arc::clone(&last.strikes),
            rows: Arc::new(columns_of(of.identity(), rows)),
        })
    }

    pub fn checksum(&self) -> u32 {
        let known = [self.opened, self.index, self.vix].into_iter();
        let listed = self.strikes.iter().copied().map(Some);
        let traded = self.calls.iter().chain(&self.puts).copied();
        known.chain(listed).chain(traded).fold(0, |sum, price| {
            let sum = crc32c::crc32c_append(sum, &[u8::from(price.is_some())]);
            crc32c::crc32c_append(sum, &price.unwrap_or_default().to_le_bytes())
        })
    }

    pub fn prices(&self) -> Prices {
        let side = |prices: &[Option<i64>]| prices.iter().copied().map(rupees).collect();
        Prices {
            strikes: strikes(&self.strikes),
            calls: side(&self.calls),
            puts: side(&self.puts),
        }
    }
}
