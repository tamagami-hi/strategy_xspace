use super::manifest::{
    Artifact, DayManifest, Manifest, ManifestError, Published, SourceManifest, canonical_date,
    invalid,
};
use super::manifest_fs::{
    artifact_name, directories, joined, lock, regular, root, source_directory, sync,
};
use super::publication_files::{
    read_day, read_index, sync_tree, verify_files, verify_sources, verify_stat,
};
use aws_lc_rs::digest::{Context, SHA256, digest};
use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use time::Date;

#[derive(Debug, Clone)]
pub enum Expected {
    Absent,
    Current(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    BeforeGeneration,
    AfterGeneration,
    BeforeIndex,
    Committed,
}

#[derive(Debug)]
pub struct Build {
    cache: PathBuf,
    archive: PathBuf,
    directory: PathBuf,
    date: Date,
    id: String,
    limit: usize,
    guard: File,
}
pub(super) struct ArtifactFile {
    file: File,
    folder: PathBuf,
    hash: Context,
    bytes: u64,
}
#[derive(Debug)]
pub struct Catalog {
    pub(super) cache: PathBuf,
    pub(super) limit: usize,
}
#[derive(Debug)]
pub struct LocatedSource {
    pub root: PathBuf,
    pub directory: PathBuf,
    pub generation: String,
    pub manifest: SourceManifest,
}

impl Build {
    pub fn begin(
        cache: &Path,
        archive: &Path,
        date: Date,
        id: &str,
        limit: usize,
    ) -> Result<Self, ManifestError> {
        super::layout::check_buffers(0, limit)?;
        canonical_date(&date.to_string())?;
        if id.is_empty()
            || id.len() > 64
            || !id
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
        {
            return Err(invalid("build id"));
        }
        let (cache, archive) = (root(cache)?, root(archive)?);
        if cache.starts_with(&archive) || archive.starts_with(&cache) {
            return Err(invalid("cache/archive alias"));
        }
        let building = directories(&cache, Path::new(".building"))?;
        let directory = joined(&building, Path::new(&format!("{date}-{id}")))?;
        fs::create_dir(&directory).map_err(|error| {
            if error.kind() == io::ErrorKind::AlreadyExists {
                ManifestError::Conflict
            } else {
                error.into()
            }
        })?;
        let guard = lock(&directory.join("build.lock"))?;
        guard.sync_all()?;
        let build = Self {
            cache,
            archive,
            directory,
            date,
            id: id.to_string(),
            limit,
            guard,
        };
        let mut owner = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(build.directory.join("build.owner"))?;
        owner.write_all(build.owner().as_bytes())?;
        owner.sync_all()?;
        sync(&build.directory)?;
        sync(&building)?;
        Ok(build)
    }
    pub fn directory(&self) -> &Path {
        &self.directory
    }
    pub(super) fn archive(&self) -> &Path {
        &self.archive
    }
    pub(super) fn date(&self) -> Date {
        self.date
    }
    pub(super) fn create(&self, source: &str, name: &str) -> Result<ArtifactFile, ManifestError> {
        artifact_name(name)?;
        let relative = source_directory(source)?;
        self.verify_owner()?;
        let folder = directories(&self.directory, &relative)?;
        let path = joined(&folder, Path::new(name))?;
        let file = OpenOptions::new().create_new(true).write(true).open(path)?;
        Ok(ArtifactFile {
            file,
            folder,
            hash: Context::new(&SHA256),
            bytes: 0,
        })
    }
    pub fn write_file(
        &self,
        source: &str,
        name: &str,
        reader: impl Read,
    ) -> Result<Artifact, ManifestError> {
        artifact_name(name)?;
        let relative = source_directory(source)?;
        self.verify_owner()?;
        let folder = directories(&self.directory, &relative)?;
        let path = joined(&folder, Path::new(name))?;
        let mut file = OpenOptions::new().create_new(true).write(true).open(path)?;
        let artifact = super::provenance::stream(reader, &mut file)?;
        file.sync_all()?;
        sync(&folder)?;
        Ok(artifact)
    }
    pub fn publish(
        &self,
        day: &DayManifest,
        expected: Expected,
    ) -> Result<Published, ManifestError> {
        self.publish_with(day, expected, &mut |_| Ok(()))
    }
    fn publish_with(
        &self,
        day: &DayManifest,
        expected: Expected,
        step: &mut impl FnMut(Phase) -> io::Result<()>,
    ) -> Result<Published, ManifestError> {
        if day.validate()? != self.date {
            return Err(invalid("build/day date disagreement"));
        }
        self.verify_owner()?;
        self.guard.sync_all()?;
        let version = directories(&self.cache, Path::new("v1"))?;
        let _manifest_guard = lock(&joined(&version, Path::new("manifest.lock"))?)?;
        let mut index = read_index(&self.cache, self.limit)?;
        let current = index.days.get(&self.date.to_string());
        let matches = match &expected {
            Expected::Absent => current.is_none(),
            Expected::Current(generation) => {
                current.is_some_and(|current| current.generation == *generation)
            }
        };
        if !matches {
            return Err(ManifestError::Conflict);
        }
        verify_files(&self.directory, day)?;
        verify_sources(day, &self.archive)?;
        let bytes = day.encode(self.limit)?;
        let published = Published {
            generation: generation(&bytes),
            extra: current.map_or_else(BTreeMap::new, |entry| entry.extra.clone()),
        };
        let metadata = joined(&self.directory, Path::new("day.json"))?;
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(metadata)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        sync_tree(&self.directory)?;
        let parent = directories(&version, Path::new(&self.date.to_string()))?;
        let destination = joined(&parent, Path::new(&published.generation))?;
        step(Phase::BeforeGeneration)?;
        rustix::fs::renameat_with(
            rustix::fs::CWD,
            &self.directory,
            rustix::fs::CWD,
            &destination,
            rustix::fs::RenameFlags::NOREPLACE,
        )
        .map_err(|error| {
            let error = io::Error::from(error);
            if error.kind() == io::ErrorKind::AlreadyExists {
                ManifestError::Conflict
            } else {
                error.into()
            }
        })?;
        sync(&parent)?;
        sync(
            self.directory
                .parent()
                .ok_or_else(|| invalid("building parent"))?,
        )?;
        step(Phase::AfterGeneration)?;
        index.days.insert(self.date.to_string(), published.clone());
        let temporary = stage_index(
            &version,
            &index,
            &format!("{}-{}", self.date, self.id),
            self.limit,
        )?;
        step(Phase::BeforeIndex)?;
        verify_files(&destination, day)?;
        verify_sources(day, &self.archive)?;
        let index_path = joined(&version, Path::new("manifest.json"))?;
        fs::rename(&temporary, &index_path)?;
        if let Err(error) = step(Phase::Committed)
            .map_err(ManifestError::from)
            .and_then(|()| sync(&version))
        {
            return Err(ManifestError::CommittedUncertain {
                generation: published.generation,
                detail: error.to_string(),
            });
        }
        Ok(published)
    }
    fn owner(&self) -> String {
        format!("SSPBUILD1\n{}\n{}\n", self.date, self.id)
    }
    fn verify_owner(&self) -> Result<(), ManifestError> {
        let path = joined(&self.directory, Path::new("build.owner"))?;
        regular(&path)?;
        if fs::metadata(&path)?.len() != self.owner().len() as u64
            || fs::read(path)? != self.owner().as_bytes()
        {
            return Err(invalid("build owner disagreement"));
        }
        Ok(())
    }
}
impl ArtifactFile {
    pub(super) fn bytes(&self) -> u64 {
        self.bytes
    }
    pub(super) fn write(&mut self, bytes: &[u8]) -> Result<(), ManifestError> {
        self.file.write_all(bytes)?;
        self.hash.update(bytes);
        self.bytes = self
            .bytes
            .checked_add(bytes.len() as u64)
            .ok_or_else(|| invalid("file length overflow"))?;
        Ok(())
    }
    pub(super) fn finish(self) -> Result<Artifact, ManifestError> {
        self.file.sync_all()?;
        sync(&self.folder)?;
        let digest = self.hash.finish();
        let mut sha256 = [0; 32];
        sha256.copy_from_slice(digest.as_ref());
        Ok(Artifact {
            bytes: self.bytes,
            sha256,
            extra: BTreeMap::new(),
        })
    }
}
impl Catalog {
    pub fn open(cache: &Path, limit: usize) -> Result<Self, ManifestError> {
        super::layout::check_buffers(0, limit)?;
        Ok(Self {
            cache: root(cache)?,
            limit,
        })
    }
    pub fn lookup(
        &self,
        date: Date,
        source: &str,
        archive: &Path,
        allow_untrusted: bool,
    ) -> Result<Option<LocatedSource>, ManifestError> {
        let Some((directory, day, generation)) = self.indexed(date)? else {
            return Ok(None);
        };
        verify_files(&directory, &day)?;
        verify_sources(&day, archive)?;
        self.located(directory, &day, generation, source, allow_untrusted)
    }
    pub fn locate(
        &self,
        date: Date,
        source: &str,
        archive: &Path,
        allow_untrusted: bool,
    ) -> Result<Option<LocatedSource>, ManifestError> {
        let Some((directory, day, generation)) = self.indexed(date)? else {
            return Ok(None);
        };
        let Some(located) = self.located(directory, &day, generation, source, allow_untrusted)?
        else {
            return Ok(None);
        };
        verify_stat(&day, source, &located.manifest, &located.directory, archive)?;
        Ok(Some(located))
    }
    fn indexed(&self, date: Date) -> Result<Option<(PathBuf, DayManifest, String)>, ManifestError> {
        canonical_date(&date.to_string())?;
        let index = read_index(&self.cache, self.limit)?;
        let Some(published) = index.days.get(&date.to_string()) else {
            return Ok(None);
        };
        let directory = joined(
            &self.cache,
            &PathBuf::from("v1")
                .join(date.to_string())
                .join(&published.generation),
        )?;
        let (day, bytes) = read_day(&directory, self.limit)?;
        if day.validate()? != date || generation(&bytes) != published.generation {
            return Err(invalid("indexed day identity"));
        }
        Ok(Some((directory, day, published.generation.clone())))
    }
    fn located(
        &self,
        directory: PathBuf,
        day: &DayManifest,
        generation: String,
        source: &str,
        allow_untrusted: bool,
    ) -> Result<Option<LocatedSource>, ManifestError> {
        let relative = source_directory(source)?;
        let Some(manifest) = day.sources.get(source) else {
            return Ok(None);
        };
        if manifest.axis_untrusted && !allow_untrusted {
            return Err(ManifestError::Untrusted);
        }
        Ok(Some(LocatedSource {
            directory: joined(&directory, &relative)?,
            root: directory,
            generation,
            manifest: manifest.clone(),
        }))
    }
}
impl LocatedSource {
    pub fn file(&self, name: &str) -> Result<PathBuf, ManifestError> {
        artifact_name(name)?;
        if !self.manifest.files.contains_key(name) {
            return Err(invalid("undeclared field"));
        }
        let path = joined(&self.directory, Path::new(name))?;
        regular(&path)?;
        Ok(path)
    }
}
pub(super) fn stage_index(
    version: &Path,
    index: &Manifest,
    tag: &str,
    limit: usize,
) -> Result<PathBuf, ManifestError> {
    let bytes = index.encode(limit)?;
    let temporary = joined(version, Path::new(&format!("manifest-{tag}.tmp")))?;
    let mut file = OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&temporary)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    sync(version)?;
    Ok(temporary)
}
pub(super) fn generation(bytes: &[u8]) -> String {
    digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/publication.rs"]
mod tests;
