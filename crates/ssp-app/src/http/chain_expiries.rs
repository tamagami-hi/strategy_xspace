use crate::http::kept_expiries::{Days, Stamp};
use ssp_core::candles::calendar::{chain_dates, chain_underlyings, index_days};
use ssp_core::candles::names::{Place, Segment, Timeframe, folder_name};
use ssp_core::catalogue::candles::{ChainExpiry, ReadExpiry};
use ssp_core::exchange::{Exchange, UnderlyingKind, exchange_of};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use time::Date;

pub const KEPT_FOLDER: &str = "candle-expiries";

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Group {
    root: PathBuf,
    timeframe: Timeframe,
    exchange: Exchange,
    folder: Option<String>,
}

impl Group {
    fn of(root: &Path, place: &Place) -> Self {
        Self {
            root: root.to_path_buf(),
            timeframe: place.timeframe,
            exchange: place.exchange,
            folder: place.folder.clone(),
        }
    }

    fn file(&self, kept: &Path) -> Option<PathBuf> {
        let folder = self.folder.as_deref()?;
        let exchange = kept
            .join(self.timeframe.folder())
            .join(self.exchange.name());
        Some(exchange.join(format!("{folder}.json")))
    }
}

#[derive(Debug, Default)]
pub struct ChainExpiries {
    kept: Option<PathBuf>,
    groups: Mutex<HashMap<Group, Arc<Mutex<Days>>>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ChainExpiries {
    pub fn kept_in(app_data: Option<&Path>) -> Self {
        Self {
            kept: app_data.map(|folder| folder.join(KEPT_FOLDER)),
            groups: Mutex::default(),
        }
    }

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
        let Some(first) = dates.first() else {
            return BTreeMap::new();
        };
        let place = |date| Place {
            timeframe: Timeframe::MINUTE,
            segment: Segment::Chain,
            exchange,
            folder: Some(folder_name(name)),
            date,
        };
        let days = self.days(&Group::of(root, &place(*first)));
        let mut days = locked(&days);
        let found = dates
            .iter()
            .filter_map(|date| Some((*date, expiry_in(&mut days, root, &place(*date))?)))
            .collect();
        days.save();
        found
    }

    pub fn read_indices(&self, root: &Path, stopped: impl Fn() -> bool) {
        for name in chain_underlyings(root) {
            if stopped() {
                return;
            }
            if let Ok(calendar) = index_days(root, &name) {
                self.of(
                    root,
                    UnderlyingKind::Index,
                    &name,
                    &chain_dates(&calendar.days),
                );
            }
        }
    }

    fn days(&self, group: &Group) -> Arc<Mutex<Days>> {
        let days = Arc::clone(locked(&self.groups).entry(group.clone()).or_default());
        locked(&days).load(|| group.file(self.kept.as_deref()?));
        days
    }
}

fn expiry_in(days: &mut Days, root: &Path, place: &Place) -> Option<Date> {
    let file = root.join(place.relative());
    let Some(stamp) = Stamp::of(&file) else {
        return days.last(place.date);
    };
    if let Some(expiry) = days.held(place.date, stamp) {
        return Some(expiry);
    }
    #[cfg(test)]
    reads::note(&file);
    let expiry = ReadExpiry.expiry(root, place)?;
    days.hold(place.date, stamp, expiry);
    Some(expiry)
}

impl ChainExpiry for ChainExpiries {
    fn expiry(&self, root: &Path, place: &Place) -> Option<Date> {
        let days = self.days(&Group::of(root, place));
        expiry_in(&mut locked(&days), root, place)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/chain_expiries.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/chain_expiries_reads.rs"]
mod reads;
