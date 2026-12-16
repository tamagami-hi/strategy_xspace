use crate::scan::archive::list_archive;
use crate::scan::{ScanIndex, ScanRecord};
use std::path::Path;

pub fn records(archive: &Path) -> Vec<ScanRecord> {
    let listing = list_archive(archive).unwrap();
    let sources = listing.by_date.values().flatten();
    sources.map(|source| source.scan()).collect()
}

pub fn scan_index(archive: &Path) -> ScanIndex {
    let mut index = ScanIndex::default();
    for record in records(archive) {
        index.insert(&record);
    }
    index
}
