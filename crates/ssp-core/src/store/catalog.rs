use super::manifest::{DayManifest, ManifestError, SourceManifest, canonical_date, invalid};
use super::manifest_fs::{artifact_name, joined, regular, root, source_directory};
use super::publication::{Expected, generation};
use super::publication_files::{read_day, read_index, verify_files, verify_sources, verify_stat};
use std::path::{Path, PathBuf};
use time::Date;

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
    pub fn due(&self, date: Date, archive: &Path) -> Result<Option<Expected>, ManifestError> {
        let Some((directory, day, generation)) = self.indexed(date)? else {
            return Ok(Some(Expected::Absent));
        };
        for (source, metadata) in &day.sources {
            let folder = joined(&directory, &source_directory(source)?)?;
            if let Err(error) = verify_stat(&day, source, metadata, &folder, archive) {
                tracing::info!(%source, %date, %error, "the stored day is rebuilt");
                return Ok(Some(Expected::Current(generation)));
            }
        }
        Ok(None)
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
