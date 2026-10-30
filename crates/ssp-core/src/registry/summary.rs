use crate::registry::key::{Key, SecurityKind};
use crate::registry::table::Registry;
use std::collections::BTreeMap;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub underlying: String,
    pub kind: SecurityKind,
    pub ids: u64,
    pub first_id: u32,
    pub last_id: u32,
    pub first_key: String,
    pub last_key: String,
    pub first_day_seen: Option<Date>,
    pub last_day_seen: Option<Date>,
}

struct Gathered<'a> {
    kind: SecurityKind,
    ids: u64,
    first: (u32, &'a Key),
    last: (u32, &'a Key),
    first_day_seen: Option<Date>,
    last_day_seen: Option<Date>,
}

pub fn groups(registry: &Registry) -> Vec<Group> {
    let mut gathered: BTreeMap<(&str, &str), Gathered<'_>> = BTreeMap::new();
    for (id, key) in registry.keys() {
        let kind = key.kind();
        let group = gathered
            .entry((key.symbol(), kind.name()))
            .or_insert(Gathered {
                kind,
                ids: 0,
                first: (id, key),
                last: (id, key),
                first_day_seen: None,
                last_day_seen: None,
            });
        group.ids += 1;
        group.last = (id, key);
        if let Some((first, last)) = registry.days_seen(id) {
            group.first_day_seen = Some(group.first_day_seen.map_or(first, |seen| seen.min(first)));
            group.last_day_seen = Some(group.last_day_seen.map_or(last, |seen| seen.max(last)));
        }
    }
    gathered
        .into_iter()
        .map(|((underlying, _), group)| Group {
            underlying: underlying.to_string(),
            kind: group.kind,
            ids: group.ids,
            first_id: group.first.0,
            last_id: group.last.0,
            first_key: group.first.1.spelling(),
            last_key: group.last.1.spelling(),
            first_day_seen: group.first_day_seen,
            last_day_seen: group.last_day_seen,
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/summary.rs"]
mod tests;
