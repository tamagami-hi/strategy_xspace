use crate::archive::layout::INDICES;
use crate::scan::{ScanKind, ScanRecord, ScanState};
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ScanIndex {
    records: BTreeMap<(Date, String), (ScanKind, ScanState)>,
}

impl ScanIndex {
    pub fn insert(&mut self, record: &ScanRecord) {
        if record.kind.is_archive() {
            let at = (record.date, record.source.clone());
            self.records.insert(at, (record.kind, record.state));
        }
    }

    pub fn state(&self, date: Date, source: &str) -> Option<(ScanKind, ScanState)> {
        self.records.get(&(date, source.to_string())).copied()
    }

    pub fn accepted(&self, date: Date, source: &str) -> bool {
        matches!(self.state(date, source), Some((_, ScanState::Accepted)))
    }

    pub fn accepted_sources_on(&self, date: Date) -> impl Iterator<Item = &str> + '_ {
        let from = (date, String::new());
        self.records
            .range(from..)
            .take_while(move |((day, _), _)| *day == date)
            .filter(|(_, (_, state))| *state == ScanState::Accepted)
            .map(|((_, source), _)| source.as_str())
    }

    pub fn accepted_chains(&self) -> BTreeSet<&str> {
        let accepted = |(kind, state): &(ScanKind, ScanState)| {
            *kind == ScanKind::ArchiveChain && *state == ScanState::Accepted
        };
        let sources = self.records.iter().filter(|(_, found)| accepted(found));
        let prefix = format!("{INDICES}/");
        sources
            .filter_map(|((_, source), _)| source.strip_prefix(prefix.as_str()))
            .collect()
    }

    pub fn is_unread(&self) -> bool {
        !self
            .records
            .values()
            .any(|(_, state)| *state == ScanState::Accepted)
    }
}
