use crate::http::kept_expiries::{Days, Retry, Stamp};
use ssp_core::candles::calendar::{chain_dates, chain_underlyings, index_days};
use ssp_core::candles::names::{Place, Segment, Timeframe, folder_name};
use ssp_core::catalogue::candles::{ChainExpiry, ReadExpiry};
use ssp_core::exchange::{Exchange, UnderlyingKind, exchange_of};
use std::collections::{BTreeMap, HashMap};
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;
use time::Date;

pub const KEPT_FOLDER: &str = "candle-expiries";

type FuturesKept = BTreeMap<(PathBuf, Place), (Stamp, Vec<Date>)>;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Group {
    root: PathBuf,
    timeframe: Timeframe,
    exchange: Exchange,
    folder: Option<String>,
}

impl Group {
    fn named(root: &Path, kind: UnderlyingKind, name: &str) -> Option<Self> {
        Some(Self {
            root: root.to_path_buf(),
            timeframe: Timeframe::MINUTE,
            exchange: exchange_of(kind, name)?,
            folder: Some(folder_name(name)),
        })
    }

    fn of(root: &Path, place: &Place) -> Self {
        Self {
            root: root.to_path_buf(),
            timeframe: place.timeframe,
            exchange: place.exchange,
            folder: place.folder.clone(),
        }
    }

    fn place(&self, date: Date) -> Place {
        Place {
            timeframe: self.timeframe,
            segment: Segment::Chain,
            exchange: self.exchange,
            folder: self.folder.clone(),
            date,
        }
    }

    fn chain_file(&self, date: Date) -> PathBuf {
        self.root.join(self.place(date).relative())
    }

    fn kept_file(&self, kept: &Path) -> Option<PathBuf> {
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
    writes: Mutex<Retry>,
    futures: Mutex<FuturesKept>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ChainExpiries {
    pub fn kept_in(app_data: Option<&Path>) -> Self {
        Self {
            kept: app_data.map(|folder| folder.join(KEPT_FOLDER)),
            ..Self::default()
        }
    }

    pub fn of(
        &self,
        root: &Path,
        kind: UnderlyingKind,
        name: &str,
        dates: &[Date],
    ) -> BTreeMap<Date, Date> {
        let group = Group::named(root, kind, name).filter(|_| !dates.is_empty());
        let Some(group) = group else {
            return BTreeMap::new();
        };
        let days = self.days(&group);
        let named = |date: &Date| Some((*date, expiry_in(&days, &group, *date)?));
        let found = dates.iter().filter_map(named).collect();
        self.save(&days);
        found
    }

    pub fn read_indices(&self, root: &Path, stopped: impl Fn() -> bool) {
        for name in chain_underlyings(root) {
            let group = Group::named(root, UnderlyingKind::Index, &name);
            let (Some(group), Ok(calendar)) = (group, index_days(root, &name)) else {
                continue;
            };
            let days = self.days(&group);
            let mut newest_first = chain_dates(&calendar.days).into_iter().rev();
            let halted = newest_first.any(|date| {
                let halted = stopped();
                if !halted {
                    expiry_in(&days, &group, date);
                }
                halted
            });
            self.save(&days);
            if halted {
                return;
            }
        }
    }

    fn days(&self, group: &Group) -> Arc<Mutex<Days>> {
        let days = Arc::clone(locked(&self.groups).entry(group.clone()).or_default());
        locked(&days).load(
            || group.kept_file(self.kept.as_deref()?),
            |date| !matches!(group.chain_file(date).try_exists(), Ok(false)),
        );
        days
    }

    fn save(&self, days: &Mutex<Days>) {
        let mut days = locked(days);
        let Some(file) = days.unsaved() else {
            return;
        };
        let (mut writes, now) = (locked(&self.writes), Instant::now());
        if !writes.is_due(now) {
            return;
        }
        match days.write() {
            Ok(()) => writes.worked(),
            Err(error) if writes.failed(now) => tracing::warn!(
                "{} is not written, so the next start reads these expiries again: {error}",
                file.display()
            ),
            Err(_) => {}
        }
    }
}

fn expiry_in(days: &Mutex<Days>, group: &Group, date: Date) -> Option<Date> {
    let file = group.chain_file(date);
    let stamp = match Stamp::of(&file) {
        Ok(stamp) => stamp,
        Err(error) => {
            if error.kind() == ErrorKind::NotFound {
                locked(days).forget(date);
            }
            return None;
        }
    };
    let held = locked(days).held(date, stamp);
    if held.is_some() {
        return held;
    }
    #[cfg(test)]
    reads::note(&file);
    let expiry = ReadExpiry.expiry(&group.root, &group.place(date))?;
    locked(days).hold(date, stamp, expiry);
    Some(expiry)
}

impl ChainExpiry for ChainExpiries {
    fn expiry(&self, root: &Path, place: &Place) -> Option<Date> {
        let group = Group::of(root, place);
        expiry_in(&self.days(&group), &group, place.date)
    }

    fn futures(&self, root: &Path, place: &Place) -> Option<Vec<Date>> {
        let file = root.join(place.relative());
        let day = (root.to_path_buf(), place.clone());
        let Ok(stamp) = Stamp::of(&file) else {
            locked(&self.futures).remove(&day);
            return None;
        };
        let held = locked(&self.futures).get(&day).cloned();
        if let Some((_, listed)) = held.filter(|(kept, _)| *kept == stamp) {
            return Some(listed);
        }
        #[cfg(test)]
        reads::note(&file);
        let listed = ReadExpiry.futures(root, place)?;
        locked(&self.futures).insert(day, (stamp, listed.clone()));
        Some(listed)
    }

    fn keep(&self) {
        let every: Vec<Arc<Mutex<Days>>> = locked(&self.groups).values().cloned().collect();
        for days in every {
            self.save(&days);
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/chain_expiries.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/chain_expiries_reads.rs"]
mod reads;
