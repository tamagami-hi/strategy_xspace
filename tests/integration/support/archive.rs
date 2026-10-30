use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

pub fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive")
}

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_tree(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

pub fn archive_copy() -> TempDir {
    let root = tempfile::tempdir().unwrap();
    copy_tree(&fixtures(), root.path());
    root
}

pub fn write_empty_day(root: &Path, underlying: &str, date: &str, expiry: &str) {
    let mut header = 0u32.to_le_bytes().to_vec();
    header.extend(2u32.to_le_bytes());
    for text in [date, underlying, expiry] {
        header.extend((text.len() as u64).to_le_bytes());
        header.extend(text.as_bytes());
    }
    header.extend(0.052603f64.to_le_bytes());
    let mut raw = (header.len() as u32).to_le_bytes().to_vec();
    raw.extend(header);
    let folder = root.join("INDICES").join(underlying);
    fs::create_dir_all(&folder).unwrap();
    let compressed = zstd::encode_all(&raw[..], 3).unwrap();
    fs::write(folder.join(format!("{date}.bin.zst")), compressed).unwrap();
}
