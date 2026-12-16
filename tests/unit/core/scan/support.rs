use crate::catalogue::matrix::MatrixDays;
use crate::scan::archive::{list_archive, scan_where};
use crate::scan::{ScanIndex, ScanRecord, Scanned};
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

pub fn scanned(archive: &Path) -> (ScanIndex, MatrixDays) {
    let Scanned { index, matrix } = scan_where(&list_archive(archive).unwrap(), |_| true);
    (index, matrix)
}
