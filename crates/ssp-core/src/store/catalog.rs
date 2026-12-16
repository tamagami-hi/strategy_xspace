use super::day_sources::DaySource;
use super::layout::VERSION_FOLDER;
use super::manifest::{
    DayManifest, Manifest, ManifestError, SourceManifest, canonical_date, invalid,
};
use super::manifest_fs::{artifact_name, joined, regular, root, source_directory};
use super::publication::{Expected, generation};
use super::publication_files::{read_day, read_index, verify_files, verify_sources, verify_stat};
use crate::registry::candle_keys::is_candle_source;
use crate::registry::table::Registry;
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
    pub fn due(
        &self,
        date: Date,
        archive: &Path,
        registry: &Registry,
    ) -> Result<Option<Expected>, ManifestError> {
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
        if let Some(source) = late_source(&day, date, archive, registry)? {
            tracing::info!(%source, %date, "the stored day is rebuilt with a source that came later");
            return Ok(Some(Expected::Current(generation)));
        }
        Ok(None)
    }
    pub fn incomplete(
        &self,
        registry: &Registry,
        archive: &Path,
    ) -> Result<Vec<Date>, ManifestError> {
        let index = read_index(&self.cache, self.limit)?;
        let mut incomplete = Vec::new();
        for date in index.days.keys() {
            let date = canonical_date(date)?;
            let late = self.held(&index, date).and_then(|held| match held {
                Some((_, day, _)) => late_source(&day, date, archive, registry),
                None => Ok(None),
            });
            match late {
                Ok(Some(_)) => incomplete.push(date),
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!(%date, %error, "the stored day was not checked for late sources");
                }
            }
        }
        Ok(incomplete)
    }
    fn indexed(&self, date: Date) -> Result<Option<(PathBuf, DayManifest, String)>, ManifestError> {
        canonical_date(&date.to_string())?;
        self.held(&read_index(&self.cache, self.limit)?, date)
    }
    fn held(
        &self,
        index: &Manifest,
        date: Date,
    ) -> Result<Option<(PathBuf, DayManifest, String)>, ManifestError> {
        let Some(published) = index.days.get(&date.to_string()) else {
            return Ok(None);
        };
        let directory = joined(
            &self.cache,
            &PathBuf::from(VERSION_FOLDER)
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
fn late_source(
    day: &DayManifest,
    date: Date,
    archive: &Path,
    registry: &Registry,
) -> Result<Option<String>, ManifestError> {
    let missing = |source: &str| !day.sources.contains_key(source);
    let archived = |source: &&str| !is_candle_source(source);
    if !registry.sources_on(date).filter(archived).any(missing) {
        return Ok(None);
    }
    let registered = DaySource::registered(archive, date, registry)?.into_iter();
    Ok(registered.map(DaySource::name).find(|name| missing(name)))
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/catalog.rs"]
mod tests;
