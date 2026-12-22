use ssp_core::candles::names::{Place, Segment, Timeframe, folder_name};
use ssp_core::catalogue::candles::{ChainExpiry, ReadExpiry};
use ssp_core::exchange::{UnderlyingKind, exchange_of};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{PoisonError, RwLock};
use std::time::SystemTime;
use time::Date;

type Stamp = (u64, Option<SystemTime>);

#[derive(Debug, Clone, Copy)]
struct Kept {
    stamp: Stamp,
    expiry: Date,
}

#[derive(Debug, Default)]
pub struct ChainExpiries {
    read: RwLock<HashMap<(PathBuf, Place), Kept>>,
}

impl ChainExpiries {
    pub fn of(
        &self,
        root: &Path,
        kind: UnderlyingKind,
        name: &str,
        dates: &[Date],
    ) -> BTreeMap<Date, Date> {
        let Some(exchange) = exchange_of(kind, name) else {
            return BTreeMap::new();
        };
        dates
            .iter()
            .filter_map(|date| {
                let place = Place {
                    timeframe: Timeframe::MINUTE,
                    segment: Segment::Chain,
                    exchange,
                    folder: Some(folder_name(name)),
                    date: *date,
                };
                Some((*date, self.expiry(root, &place)?))
            })
            .collect()
    }
}

impl ChainExpiry for ChainExpiries {
    fn expiry(&self, root: &Path, place: &Place) -> Option<Date> {
        let key = (root.to_path_buf(), place.clone());
        let kept = self
            .read
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&key)
            .copied();
        let Ok(file) = fs::metadata(root.join(place.relative())) else {
            return kept.map(|kept| kept.expiry);
        };
        let stamp = (file.len(), file.modified().ok());
        if let Some(kept) = kept.filter(|kept| kept.stamp == stamp) {
            return Some(kept.expiry);
        }
        let expiry = ReadExpiry.expiry(root, place)?;
        let mut read = self.read.write().unwrap_or_else(PoisonError::into_inner);
        read.insert(key, Kept { stamp, expiry });
        Some(expiry)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/chain_expiries.rs"]
mod tests;
