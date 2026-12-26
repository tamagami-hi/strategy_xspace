use crate::archive::chain::columns::Side;
use crate::whatif::peak::{NoPeak, Peak, Peaks, Untold};
use crate::whatif::picture_report::{Told, shown, side_name};
use crate::whatif::played::PlayedDay;
use crate::whatif::price::Contract;
use serde_json::{Value, json};

const PAISE: f64 = 100.0;
const HEADS: [&str; 8] = [
    "highest",
    "at",
    "index then",
    "again at",
    "still",
    "index",
    "time",
    "volatility",
];

pub(super) fn told_peak(found: Result<Peak, NoPeak>) -> Value {
    match found {
        Ok(peak) => peak.untested(),
        Err(why) => json!({"missing": {"peak": why.name()}}),
    }
}

fn rupees(paise: i64) -> String {
    shown(Some(paise as f64 / PAISE))
}

impl<D: PlayedDay> Told<'_, D> {
    pub(super) fn peaks(&self) -> Peaks<'_> {
        Peaks::read(self.day, self.known, self.behind, self.dialled)
    }

    pub(super) fn straddle(&self) -> Option<[Contract; 2]> {
        let strike = self.picture.strike?;
        Some([Side::Call, Side::Put].map(|side| Contract { side, strike }))
    }

    fn peak_row(&self, name: &str, peak: &Peak) -> String {
        let (level, still) = match peak.again {
            Ok(again) => (rupees(again.level_paise), rupees(again.still_paise)),
            Err(Untold::OutOfReach) => ("too far".to_string(), shown(None)),
            Err(_) => (shown(None), shown(None)),
        };
        let went = peak.went.ok();
        let went = went.map(|went| [went.index_paise, went.time_paise, went.cooled_paise]);
        let [index, time, cooled] = match went {
            Some(went) => went.map(rupees),
            None => std::array::from_fn(|_| shown(None)),
        };
        let row = [
            rupees(peak.highest.paise),
            self.clock_at(peak.highest.second),
            peak.index_then_paise.map_or(shown(None), rupees),
            level,
            still,
            index,
            time,
            cooled,
        ];
        let row: String = row.iter().map(|cell| format!("{cell:>12}")).collect();
        format!("{name:<24}{row}")
    }

    pub(super) fn peaks_text(&self) -> Vec<String> {
        let peaks = self.peaks();
        let options = self.picture.options.iter().map(|drawn| {
            let of = drawn.contract;
            (format!("{} {}", of.strike, side_name(of.side)), vec![of])
        });
        let straddle = self.straddle();
        let straddle = straddle.map(|legs| (format!("{} straddle", legs[0].strike), legs.to_vec()));
        let rows = options.chain(straddle).filter_map(|(name, legs)| {
            let peak = peaks.of(&legs).ok()?;
            let way = peak.way.name();
            let since = self.clock_at(peak.since);
            Some(self.peak_row(&format!("{name}, {way} {since}"), &peak))
        });
        let rows: Vec<String> = rows.collect();
        if rows.is_empty() {
            return vec!["No option here has a peak: no fast move so far.".to_string()];
        }
        let heads: String = HEADS.iter().map(|head| format!("{head:>12}")).collect();
        let head = format!("{:<24}{heads}", "since a fast move");
        std::iter::once(head).chain(rows).collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/picture_peak.rs"]
mod tests;
