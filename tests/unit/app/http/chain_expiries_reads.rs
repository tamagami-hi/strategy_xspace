use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

static READS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

pub(super) fn note(file: &Path) {
    let mut reads = READS.lock().unwrap_or_else(PoisonError::into_inner);
    reads.push(file.to_path_buf());
}

pub(super) fn take(root: &Path) -> Vec<String> {
    let mut reads = READS.lock().unwrap_or_else(PoisonError::into_inner);
    let (mut under, others): (Vec<PathBuf>, Vec<PathBuf>) =
        reads.drain(..).partition(|file| file.starts_with(root));
    *reads = others;
    under.sort();
    let named = under.iter().filter_map(|file| file.file_name()?.to_str());
    named
        .map(|name| name.trim_end_matches(".bin.zst").to_string())
        .collect()
}
