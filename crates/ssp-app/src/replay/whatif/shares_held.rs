use crate::check_whatif_shares::{WEIGHTS_FILE, lists, read_movers};
use ssp_core::whatif::answered::Method;
use ssp_core::whatif::behind::Behind;
use ssp_core::whatif::days::Index;
use ssp_core::whatif::given::{LATEST, Learnt, Refused, hours_then};
use ssp_core::whatif::given_seen::placed;
use ssp_core::whatif::mover::Mover;
use ssp_core::whatif::offered::Offered;
use ssp_core::whatif::past_table::PastTable;
use ssp_core::whatif::shares::BANKS;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use time::Date;

const SHARES: &str = "shares";
const MOST_LEARNT: usize = 64;
const NOT_TESTED: &str = "not_tested";

#[derive(Debug)]
pub struct SharesHeld {
    movers: Vec<Mover>,
    offered: Option<Offered>,
    learnt: Mutex<BTreeMap<(Date, String), Option<Learnt>>>,
}

impl SharesHeld {
    pub fn read(whatif: &Path, asked: (Index, Method), table: &PastTable) -> Option<Self> {
        let folder = whatif.join(SHARES);
        if !folder.is_dir() {
            return None;
        }
        let read = Self::held(&folder, asked, table);
        read.inspect_err(|why| {
            tracing::warn!("what if: the shares are not read, so none is asked about: {why}");
        })
        .ok()
    }

    fn held(
        folder: &Path,
        (index, method): (Index, Method),
        table: &PastTable,
    ) -> Result<Self, String> {
        let lists = Arc::new(lists(&folder.join(WEIGHTS_FILE))?);
        let (movers, _) = read_movers(folder, table)?;
        let movers = movers.into_iter().map(|mover| mover.by_the_lists(&lists));
        Ok(Self {
            movers: movers.collect(),
            offered: Offered::read(folder, index, method)?,
            learnt: Mutex::default(),
        })
    }

    pub fn on(&self, date: Date) -> Vec<&Mover> {
        let placed = placed(&self.movers, date).into_iter();
        let listed = placed.filter(|(_, mover)| mover.weight(date).is_some());
        listed.map(|(_, mover)| mover).collect()
    }

    pub fn sizes(&self) -> impl Iterator<Item = (&str, [f64; 2])> {
        let of = |mover: &'_ Mover| mover.sizes_apart();
        let each = self.movers.iter().map(move |mover| (mover, of(mover)));
        each.filter_map(|(mover, sizes)| Some((mover.name.as_str(), sizes?)))
    }

    pub fn shuts(&self, mover: &Mover, from: usize) -> Option<&'static str> {
        if from > LATEST {
            return Some(Refused::TooLate.name());
        }
        let offered = self.offered.as_ref();
        let holds = offered.is_some_and(|offered| offered.holds(mover.name == BANKS, from));
        (!holds).then_some(NOT_TESTED)
    }

    pub fn learnt(&self, (date, behind): (Date, &Behind), mover: &Mover) -> Option<Learnt> {
        let held = || self.learnt.lock().unwrap_or_else(PoisonError::into_inner);
        let key = (date, mover.name.clone());
        if let Some(learnt) = held().get(&key) {
            return *learnt;
        }
        let learnt = Learnt::of(&hours_then(behind, mover));
        let mut held = held();
        if held.len() >= MOST_LEARNT {
            held.clear();
        }
        held.insert(key, learnt);
        learnt
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/replay/whatif/shares_held.rs"]
mod tests;
