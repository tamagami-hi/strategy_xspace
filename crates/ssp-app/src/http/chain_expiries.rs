use ssp_core::candles::calendar::chain_expiries;
use ssp_core::exchange::UnderlyingKind;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;
use std::sync::{PoisonError, RwLock};
use time::Date;

type Named = (UnderlyingKind, String);

#[derive(Debug, Default)]
pub struct ChainExpiries {
    read: RwLock<HashMap<Named, BTreeMap<Date, Date>>>,
}

impl ChainExpiries {
    pub fn of(
        &self,
        root: &Path,
        kind: UnderlyingKind,
        name: &str,
        dates: &[Date],
    ) -> BTreeMap<Date, Date> {
        let named = (kind, name.to_string());
        let kept = self.kept(&named);
        let unread: Vec<Date> = dates
            .iter()
            .filter(|date| !kept.contains_key(date))
            .copied()
            .collect();
        let found = chain_expiries(root, kind, name, &unread);
        if !found.is_empty() {
            let mut read = self.read.write().unwrap_or_else(PoisonError::into_inner);
            read.entry(named).or_default().extend(&found);
        }
        dates
            .iter()
            .filter_map(|date| {
                let expiry = kept.get(date).or_else(|| found.get(date))?;
                Some((*date, *expiry))
            })
            .collect()
    }

    fn kept(&self, named: &Named) -> BTreeMap<Date, Date> {
        let read = self.read.read().unwrap_or_else(PoisonError::into_inner);
        read.get(named).cloned().unwrap_or_default()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/chain_expiries.rs"]
mod tests;
