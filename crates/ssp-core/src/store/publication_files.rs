use super::layout::VERSION_FOLDER;
use super::manifest::{
    DayManifest, Manifest, ManifestError, SourceManifest, canonical_date, invalid,
};
use super::manifest_fs::{joined, regular, source_directory, sync};
use crate::archive::layout::{MatrixKind, chain_day_files, matrix_day_files};
use crate::registry::register::underlying_of;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

pub(super) fn metadata_bytes(path: &Path, limit: usize) -> Result<Vec<u8>, ManifestError> {
    regular(path)?;
    let length = usize::try_from(fs::metadata(path)?.len())
        .map_err(|_| invalid("metadata length overflow"))?;
    super::layout::check_buffers(length, limit)?;
    let bytes = fs::read(path)?;
    super::layout::check_buffers(bytes.len(), limit)?;
    Ok(bytes)
}
pub(super) fn read_index(cache: &Path, limit: usize) -> Result<Manifest, ManifestError> {
    let path = joined(cache, &Path::new(VERSION_FOLDER).join("manifest.json"))?;
    match fs::symlink_metadata(&path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Manifest::default()),
        Err(error) => Err(error.into()),
        Ok(_) => Manifest::decode(&metadata_bytes(&path, limit)?, limit),
    }
}
pub(super) fn read_day(
    directory: &Path,
    limit: usize,
) -> Result<(DayManifest, Vec<u8>), ManifestError> {
    let path = joined(directory, Path::new("day.json"))?;
    let bytes = metadata_bytes(&path, limit)?;
    Ok((super::manifest_io::decode(&bytes, limit)?, bytes))
}
fn verify_segment_set(
    day: &DayManifest,
    source: &str,
    metadata: &SourceManifest,
    archive: &Path,
) -> Result<(), ManifestError> {
    let date = canonical_date(&day.date)?;
    let current = if let Some(underlying) = underlying_of(source) {
        chain_day_files(archive, underlying, date)?.map(|files| files.segments)
    } else {
        let kind = MatrixKind::from_folder(source).ok_or_else(|| invalid("archive source"))?;
        matrix_day_files(archive, kind, date)?.map(|files| files.segments)
    }
    .unwrap_or_default();
    if current.len() != metadata.provenance.len()
        || current
            .iter()
            .zip(&metadata.provenance)
            .any(|(file, provenance)| file.relative != provenance.relative)
    {
        return Err(ManifestError::Changed(format!(
            "{source} {} segment set",
            day.date
        )));
    }
    Ok(())
}
pub(super) fn verify_sources(day: &DayManifest, archive: &Path) -> Result<(), ManifestError> {
    for (source, metadata) in &day.sources {
        verify_segment_set(day, source, metadata, archive)?;
        for provenance in &metadata.provenance {
            provenance.verify(archive)?;
        }
    }
    day.bytes()?;
    Ok(())
}
pub(super) fn verify_stat(
    day: &DayManifest,
    source: &str,
    metadata: &SourceManifest,
    directory: &Path,
    archive: &Path,
) -> Result<(), ManifestError> {
    verify_segment_set(day, source, metadata, archive)?;
    for provenance in &metadata.provenance {
        provenance.verify_stat(archive)?;
    }
    for (name, file) in &metadata.files {
        let path = joined(directory, Path::new(name))?;
        regular(&path)?;
        if fs::metadata(&path)?.len() != file.bytes {
            return Err(invalid("artifact length"));
        }
    }
    Ok(())
}
pub(super) fn verify_files(directory: &Path, day: &DayManifest) -> Result<(), ManifestError> {
    let mut expected = BTreeSet::new();
    let mut folders = BTreeSet::new();
    for (source, metadata) in &day.sources {
        let relative = source_directory(source)?;
        for parent in relative
            .ancestors()
            .filter(|path| !path.as_os_str().is_empty())
        {
            folders.insert(parent.to_path_buf());
        }
        for (name, expected_file) in &metadata.files {
            let file = relative.join(name);
            let path = joined(directory, &file)?;
            let actual = super::provenance::artifact(&path)?;
            if actual.bytes != expected_file.bytes || actual.sha256 != expected_file.sha256 {
                return Err(invalid("artifact length or checksum"));
            }
            expected.insert(file);
        }
    }
    walk(directory, Path::new(""), &mut expected, &folders)?;
    if !expected.is_empty() {
        return Err(invalid("missing declared artifact"));
    }
    Ok(())
}
fn walk(
    root: &Path,
    relative: &Path,
    expected: &mut BTreeSet<PathBuf>,
    folders: &BTreeSet<PathBuf>,
) -> Result<(), ManifestError> {
    for entry in fs::read_dir(root.join(relative))? {
        let entry = entry?;
        let path = relative.join(entry.file_name());
        let kind = entry.file_type()?;
        if kind.is_dir() && folders.contains(&path) {
            walk(root, &path, expected, folders)?;
        } else if kind.is_file()
            && (expected.remove(&path)
                || (relative.as_os_str().is_empty()
                    && matches!(
                        entry.file_name().to_str(),
                        Some("build.owner" | "build.lock" | "day.json")
                    )))
        {
        } else {
            return Err(invalid("undeclared or nonregular staged path"));
        }
    }
    Ok(())
}
pub(super) fn sync_tree(directory: &Path) -> Result<(), ManifestError> {
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            sync_tree(&entry.path())?;
        } else {
            regular(&entry.path())?;
            sync(&entry.path())?;
        }
    }
    sync(directory)
}
