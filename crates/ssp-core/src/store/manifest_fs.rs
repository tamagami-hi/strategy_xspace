use super::manifest::{ManifestError, invalid};
use crate::archive::layout::MatrixKind;
use crate::registry::register::underlying_of;
use std::fs::{self, File, OpenOptions};
use std::path::{Component, Path, PathBuf};

pub(super) fn source_directory(source: &str) -> Result<PathBuf, ManifestError> {
    if let Some(underlying) = underlying_of(source) {
        return Ok(PathBuf::from("index").join(underlying.name()));
    }
    match MatrixKind::from_folder(source) {
        Some(MatrixKind::Stocks) => Ok(PathBuf::from("stocks")),
        Some(MatrixKind::IndexFno) => Ok(PathBuf::from("index_fno")),
        None => Err(invalid("source qualifier")),
    }
}
pub(super) fn artifact_name(name: &str) -> Result<(), ManifestError> {
    if matches!(name, "grid.bin" | "securities.bin") {
        return Ok(());
    }
    let stem = name
        .strip_suffix(".col")
        .ok_or_else(|| invalid("artifact name"))?;
    if stem.is_empty()
        || stem.len() > 64
        || !stem
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
    {
        return Err(invalid("artifact name"));
    }
    Ok(())
}
pub(super) fn is_generation(text: &str) -> bool {
    text.len() == 64
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}
pub(super) fn root(path: &Path) -> Result<PathBuf, ManifestError> {
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.file_type().is_symlink() {
        return Err(invalid("root is not a real directory"));
    }
    Ok(fs::canonicalize(path)?)
}
pub(super) fn joined(root: &Path, relative: &Path) -> Result<PathBuf, ManifestError> {
    if relative.as_os_str().is_empty() {
        return Err(invalid("empty relative path"));
    }
    let mut path = root.to_path_buf();
    let mut normalized = PathBuf::new();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(invalid("unsafe relative path"));
        };
        normalized.push(name);
        path.push(name);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(invalid("symlink path"));
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    if normalized.as_os_str() != relative.as_os_str() {
        return Err(invalid("relative path alias"));
    }
    Ok(path)
}
pub(super) fn directories(root: &Path, relative: &Path) -> Result<PathBuf, ManifestError> {
    joined(root, relative)?;
    let mut path = root.to_path_buf();
    for component in relative.components() {
        let Component::Normal(name) = component else {
            return Err(invalid("directory component"));
        };
        path.push(name);
        match fs::create_dir(&path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                if !fs::symlink_metadata(&path)?.is_dir() {
                    return Err(invalid("directory collision"));
                }
            }
            Err(error) => return Err(error.into()),
        }
    }
    Ok(path)
}
pub(super) fn regular(path: &Path) -> Result<(), ManifestError> {
    if !fs::symlink_metadata(path)?.file_type().is_file() {
        return Err(invalid("not a regular file"));
    }
    Ok(())
}
pub(super) fn lock(path: &Path) -> Result<File, ManifestError> {
    if path.exists() {
        regular(path)?;
    }
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)?;
    file.lock()?;
    Ok(file)
}
pub(super) fn sync(path: &Path) -> Result<(), ManifestError> {
    File::open(path)?.sync_all()?;
    Ok(())
}
