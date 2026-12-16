use super::layout::VERSION_FOLDER;
use super::manifest::{DayManifest, Manifest, ManifestError, canonical_date, invalid};
use super::manifest_fs::{is_generation, joined, lock, sync};
use super::provenance::modified_ns;
use super::publication::{Catalog, generation, is_staged_index, stage_index};
use super::publication_files::{metadata_bytes, read_day, read_index};
use std::collections::BTreeSet;
use std::fs::{self, File, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;
use time::Date;

const DAY_FILE: &str = "day.json";
const OWNER_FILE: &str = "build.owner";
const OWNER_MAGIC: &[u8] = b"SSPBUILD1\n";

#[derive(Debug)]
pub struct Pin {
    file: File,
}

impl Pin {
    pub(super) fn take(root: &Path) -> Result<Self, ManifestError> {
        let path = root.join(DAY_FILE);
        let file = File::open(&path)?;
        match file.try_lock_shared() {
            Ok(()) => {}
            Err(TryLockError::WouldBlock) => {
                return Err(ManifestError::Changed("the day is being evicted".into()));
            }
            Err(TryLockError::Error(error)) => return Err(error.into()),
        }
        fs::symlink_metadata(&path)?;
        Ok(Self { file })
    }

    pub(super) fn touch(&self) {
        if let Err(error) = self.file.set_modified(SystemTime::now()) {
            tracing::debug!(%error, "the replay time was not recorded");
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredDay {
    pub date: Date,
    pub generation: String,
    pub bytes: u64,
    pub last_replayed_ns: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Enforced {
    pub used_bytes: u64,
    pub evicted: Vec<Date>,
    pub pinned: Vec<Date>,
}

struct Tree {
    path: PathBuf,
    bytes: u64,
}

fn tree_bytes(day: &DayManifest, encoded: usize) -> Result<u64, ManifestError> {
    day.bytes()?
        .checked_add(encoded as u64)
        .ok_or_else(|| invalid("day byte count overflow"))
}

fn familiar(path: &Path, limit: usize) -> Option<Tree> {
    let name = path.file_name()?.to_str()?;
    if !is_generation(name) {
        return None;
    }
    let (day, bytes) = read_day(path, limit).ok()?;
    let owner = metadata_bytes(&path.join(OWNER_FILE), limit).ok()?;
    if generation(&bytes) != name || !owner.starts_with(OWNER_MAGIC) {
        return None;
    }
    Some(Tree {
        path: path.to_path_buf(),
        bytes: tree_bytes(&day, bytes.len()).ok()?,
    })
}

fn exclusive(root: &Path) -> Result<Option<File>, ManifestError> {
    let file = File::open(root.join(DAY_FILE))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(error)) => Err(error.into()),
    }
}

fn index_lock(version: &Path) -> Result<File, ManifestError> {
    let guard = lock(&joined(version, Path::new("manifest.lock"))?)?;
    for entry in fs::read_dir(version)? {
        let entry = entry?;
        if entry.file_type()?.is_file() && is_staged_index(&entry.file_name()) {
            fs::remove_file(entry.path())?;
        }
    }
    Ok(guard)
}

fn remove_tree(tree: &Tree) -> Result<(), ManifestError> {
    fs::remove_dir_all(&tree.path)?;
    if let Some(parent) = tree.path.parent() {
        match fs::remove_dir(parent) {
            Err(error) if error.kind() != io::ErrorKind::DirectoryNotEmpty => {
                return Err(error.into());
            }
            _ => sync(parent.parent().unwrap_or(parent))?,
        }
    }
    Ok(())
}

impl Catalog {
    fn version(&self) -> Result<PathBuf, ManifestError> {
        joined(&self.cache, Path::new(VERSION_FOLDER))
    }

    pub fn days(&self) -> Result<Vec<StoredDay>, ManifestError> {
        let index = read_index(&self.cache, self.limit)?;
        let version = self.version()?;
        let mut days = Vec::with_capacity(index.days.len());
        for (date, published) in &index.days {
            let root = version.join(date).join(&published.generation);
            let (day, bytes) = read_day(&root, self.limit)?;
            days.push(StoredDay {
                date: canonical_date(date)?,
                generation: published.generation.clone(),
                bytes: tree_bytes(&day, bytes.len())?,
                last_replayed_ns: modified_ns(&fs::metadata(root.join(DAY_FILE))?)?,
            });
        }
        Ok(days)
    }

    pub fn enforce(&self, budget_bytes: u64) -> Result<Enforced, ManifestError> {
        let version = self.version()?;
        if !version.exists() {
            return Ok(Enforced::default());
        }
        let _guard = index_lock(&version)?;
        let mut index = read_index(&self.cache, self.limit)?;
        let superseded = self.superseded(&version, &index)?;
        let mut enforced = Enforced::default();
        let mut retained = 0;
        for tree in superseded {
            match exclusive(&tree.path)? {
                Some(_exclusive) => remove_tree(&tree)?,
                None => retained += tree.bytes,
            }
        }
        let mut days = self.days()?;
        days.sort_by_key(|day| (day.last_replayed_ns, day.date));
        let mut used = retained + days.iter().map(|day| day.bytes).sum::<u64>();
        for day in days {
            if used <= budget_bytes {
                break;
            }
            if self.evict_one(&version, &mut index, &day, &mut enforced)? {
                used -= day.bytes;
            }
        }
        enforced.used_bytes = used;
        Ok(enforced)
    }

    pub fn evict(&self, dates: &[Date]) -> Result<Enforced, ManifestError> {
        let version = self.version()?;
        if !version.exists() {
            return Ok(Enforced::default());
        }
        let _guard = index_lock(&version)?;
        let mut index = read_index(&self.cache, self.limit)?;
        let mut enforced = Enforced::default();
        for day in self.days()? {
            if dates.contains(&day.date) {
                self.evict_one(&version, &mut index, &day, &mut enforced)?;
            }
        }
        enforced.used_bytes = self.days()?.iter().map(|day| day.bytes).sum();
        Ok(enforced)
    }

    fn evict_one(
        &self,
        version: &Path,
        index: &mut Manifest,
        day: &StoredDay,
        enforced: &mut Enforced,
    ) -> Result<bool, ManifestError> {
        let root = version.join(day.date.to_string()).join(&day.generation);
        let Some(_exclusive) = exclusive(&root)? else {
            enforced.pinned.push(day.date);
            return Ok(false);
        };
        index.days.remove(&day.date.to_string());
        let temporary = stage_index(version, index, "evict", self.limit)?;
        fs::rename(&temporary, version.join("manifest.json"))?;
        sync(version)?;
        if let Some(tree) = familiar(&root, self.limit) {
            remove_tree(&tree)?;
        }
        enforced.evicted.push(day.date);
        Ok(true)
    }

    fn superseded(&self, version: &Path, index: &Manifest) -> Result<Vec<Tree>, ManifestError> {
        let current: BTreeSet<&str> = index
            .days
            .values()
            .map(|published| published.generation.as_str())
            .collect();
        let mut trees = Vec::new();
        for date in fs::read_dir(version)? {
            let date = date?;
            if !date.file_type()?.is_dir() {
                continue;
            }
            for entry in fs::read_dir(date.path())? {
                let entry = entry?;
                let name = entry.file_name();
                let is_current = name.to_str().is_some_and(|name| current.contains(name));
                if !is_current && let Some(tree) = familiar(&entry.path(), self.limit) {
                    trees.push(tree);
                }
            }
        }
        Ok(trees)
    }

    pub fn discard_abandoned(&self) -> Result<Vec<String>, ManifestError> {
        let building = joined(&self.cache, Path::new(".building"))?;
        if !building.exists() {
            return Ok(Vec::new());
        }
        let mut discarded = Vec::new();
        for entry in fs::read_dir(&building)? {
            let entry = entry?;
            let path = entry.path();
            let owned = metadata_bytes(&path.join(OWNER_FILE), self.limit)
                .is_ok_and(|owner| owner.starts_with(OWNER_MAGIC));
            if !owned {
                continue;
            }
            let guard = File::open(path.join("build.lock"))?;
            match guard.try_lock() {
                Ok(()) => {
                    fs::remove_dir_all(&path)?;
                    discarded.push(entry.file_name().to_string_lossy().into_owned());
                }
                Err(TryLockError::WouldBlock) => {}
                Err(TryLockError::Error(error)) => return Err(error.into()),
            }
        }
        discarded.sort();
        Ok(discarded)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/budget.rs"]
pub(crate) mod tests;
