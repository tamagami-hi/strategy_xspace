use super::Error;
use super::grid::SourceGrid;
use crate::archive::chain::header::ist_date;
use crate::archive::layout::{parse_date, parse_day_file_name};
use crate::registry::register::underlying_of;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use time::Date;

pub(crate) use super::manifest_grid::grid_digest;

const REQUIRED_ARTIFACTS: [&str; 3] = ["grid.bin", "ts_ms.col", "keys.bin"];
pub const STORE_SCHEMA: u32 = 2;

#[derive(Debug, thiserror::Error)]
pub enum ManifestError {
    #[error("manifest I/O: {0}")]
    Io(String),
    #[error("invalid manifest: {0}")]
    Invalid(String),
    #[error("source changed: {0}")]
    Changed(String),
    #[error("publication conflicts with the current generation")]
    Conflict,
    #[error("axis_untrusted requires explicit opt-in")]
    Untrusted,
    #[error("unsupported manifest schema {0}")]
    Unsupported(u32),
    #[error(transparent)]
    Limit(#[from] Error),
    #[error("generation {generation} is committed but its directory sync is uncertain: {detail}")]
    CommittedUncertain { generation: String, detail: String },
}

impl ManifestError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Io(_) => "io",
            Self::Invalid(_) => "invalid",
            Self::Changed(_) => "changed",
            Self::Conflict => "conflict",
            Self::Untrusted => "untrusted",
            Self::Unsupported(_) => "schema",
            Self::Limit(_) => "limit",
            Self::CommittedUncertain { .. } => "committed_uncertain",
        }
    }
}
impl From<std::io::Error> for ManifestError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}
impl From<serde_json::Error> for ManifestError {
    fn from(error: serde_json::Error) -> Self {
        Self::Invalid(error.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Artifact {
    pub bytes: u64,
    pub sha256: [u8; 32],
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    pub relative: String,
    pub schema_version: u32,
    pub bytes: u64,
    pub modified_ns: u64,
    pub compressed_sha256: [u8; 32],
    pub raw_sha256: [u8; 32],
    pub valid_frames: u64,
    pub refused_frames: u64,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceManifest {
    pub frames: u64,
    pub duplicates: u64,
    pub refused: u64,
    pub axis_untrusted: bool,
    pub first_timestamp_ms: Option<u64>,
    pub last_timestamp_ms: Option<u64>,
    pub slots: u32,
    pub grid_sha256: [u8; 32],
    pub provenance: Vec<Provenance>,
    #[serde(deserialize_with = "super::manifest_io::unique_map")]
    pub files: BTreeMap<String, Artifact>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayManifest {
    pub ssp_schema: u32,
    pub date: String,
    pub built_at_ms: u64,
    #[serde(deserialize_with = "super::manifest_io::unique_map")]
    pub sources: BTreeMap<String, SourceManifest>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Published {
    pub generation: String,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub ssp_schema: u32,
    #[serde(deserialize_with = "super::manifest_io::unique_map")]
    pub days: BTreeMap<String, Published>,
    #[serde(flatten)]
    pub extra: BTreeMap<String, Value>,
}

impl Manifest {
    pub fn decode(bytes: &[u8], limit: usize) -> Result<Self, ManifestError> {
        let manifest: Self = super::manifest_io::decode(bytes, limit)?;
        manifest.validate()?;
        Ok(manifest)
    }
    pub fn encode(&self, limit: usize) -> Result<Vec<u8>, ManifestError> {
        self.validate()?;
        super::manifest_io::encode(self, limit)
    }
    pub(super) fn validate(&self) -> Result<(), ManifestError> {
        schema(self.ssp_schema)?;
        for (date, published) in &self.days {
            canonical_date(date)?;
            if !super::manifest_fs::is_generation(&published.generation) {
                return Err(invalid("generation path"));
            }
        }
        Ok(())
    }
}
impl Default for Manifest {
    fn default() -> Self {
        Self {
            ssp_schema: STORE_SCHEMA,
            days: BTreeMap::new(),
            extra: BTreeMap::new(),
        }
    }
}
impl SourceManifest {
    pub fn new(
        grid: &SourceGrid,
        provenance: Vec<Provenance>,
        files: BTreeMap<String, Artifact>,
        emitted_frames: u64,
    ) -> Result<Self, ManifestError> {
        if emitted_frames != grid.len() as u64 {
            return Err(invalid("emitted frame count"));
        }
        let manifest = Self {
            frames: emitted_frames,
            duplicates: grid.duplicates(),
            refused: grid.refused_frames(),
            axis_untrusted: grid.axis_untrusted(),
            first_timestamp_ms: grid
                .bounds()
                .and_then(|(first, _)| grid.timestamp_ms(first)),
            last_timestamp_ms: grid.bounds().and_then(|(_, last)| grid.timestamp_ms(last)),
            slots: u32::try_from(grid.keys().len()).map_err(|_| invalid("slot count"))?,
            grid_sha256: grid_digest(grid),
            provenance,
            files,
            extra: BTreeMap::new(),
        };
        manifest.validate_grid(grid)?;
        Ok(manifest)
    }
    pub fn validate_grid(&self, grid: &SourceGrid) -> Result<(), ManifestError> {
        self.validate(grid.source(), grid.date())?;
        if self.frames != grid.len() as u64
            || self.slots as usize != grid.keys().len()
            || self.grid_sha256 != grid_digest(grid)
            || self.duplicates != grid.duplicates()
            || self.refused != grid.refused_frames()
            || self.axis_untrusted != grid.axis_untrusted()
            || self.first_timestamp_ms
                != grid
                    .bounds()
                    .and_then(|(first, _)| grid.timestamp_ms(first))
            || self.last_timestamp_ms != grid.bounds().and_then(|(_, last)| grid.timestamp_ms(last))
        {
            return Err(invalid("source grid disagreement"));
        }
        Ok(())
    }
    pub fn validate(&self, source: &str, date: Date) -> Result<(), ManifestError> {
        super::manifest_fs::source_directory(source)?;
        if self.provenance.is_empty()
            || REQUIRED_ARTIFACTS
                .iter()
                .any(|name| !self.files.contains_key(*name))
            || self.frames > 86_400
        {
            return Err(invalid("source counts or artifact set"));
        }
        match (self.frames, self.first_timestamp_ms, self.last_timestamp_ms) {
            (0, None, None) if self.slots == 0 => {}
            (frames, Some(first), Some(last))
                if frames > 0
                    && self.slots > 0
                    && first <= last
                    && ist_date(first) == Some(date)
                    && ist_date(last) == Some(date)
                    && frames <= last / 1000 - first / 1000 + 1 => {}
            _ => return Err(invalid("capture timestamps or count")),
        }
        let (mut valid, mut refused, mut previous) = (0u64, 0u64, 0u32);
        for provenance in &self.provenance {
            let (folder, name) = provenance
                .relative
                .rsplit_once('/')
                .ok_or_else(|| invalid("archive path"))?;
            let file = parse_day_file_name(name).ok_or_else(|| invalid("archive file name"))?;
            if folder != source
                || file.date != date
                || file.segment <= previous
                || provenance.bytes == 0
                || !matches!(provenance.schema_version, 1 | 2)
                || (underlying_of(source).is_none() && provenance.schema_version != 1)
            {
                return Err(invalid("archive date, source, segment or schema"));
            }
            previous = file.segment;
            valid = valid
                .checked_add(provenance.valid_frames)
                .ok_or_else(|| invalid("valid count overflow"))?;
            refused = refused
                .checked_add(provenance.refused_frames)
                .ok_or_else(|| invalid("refused count overflow"))?;
        }
        let expected = self
            .frames
            .checked_add(self.duplicates)
            .ok_or_else(|| invalid("frame count overflow"))?;
        let untrusted = underlying_of(source).is_some()
            && self.provenance.iter().any(|p| p.schema_version == 1);
        if valid != expected || refused != self.refused || self.axis_untrusted != untrusted {
            return Err(invalid("provenance count or trust disagreement"));
        }
        for name in self.files.keys() {
            super::manifest_fs::artifact_name(name)?;
        }
        Ok(())
    }
}
impl DayManifest {
    pub fn new(
        date: Date,
        built_at_ms: u64,
        sources: BTreeMap<String, SourceManifest>,
    ) -> Result<Self, ManifestError> {
        let day = Self {
            ssp_schema: STORE_SCHEMA,
            date: date.to_string(),
            built_at_ms,
            sources,
            extra: BTreeMap::new(),
        };
        day.validate()?;
        Ok(day)
    }
    pub fn encode(&self, limit: usize) -> Result<Vec<u8>, ManifestError> {
        self.validate()?;
        super::manifest_io::encode(self, limit)
    }
    pub(super) fn validate(&self) -> Result<Date, ManifestError> {
        schema(self.ssp_schema)?;
        let date = canonical_date(&self.date)?;
        if self.sources.is_empty() {
            return Err(invalid("day has no sources"));
        }
        for (source, manifest) in &self.sources {
            manifest.validate(source, date)?;
        }
        Ok(date)
    }
    pub fn bytes(&self) -> Result<u64, ManifestError> {
        self.sources
            .values()
            .flat_map(|source| source.files.values())
            .try_fold(0u64, |bytes, file| {
                bytes
                    .checked_add(file.bytes)
                    .ok_or_else(|| invalid("artifact byte count overflow"))
            })
    }
}
pub(super) fn invalid(detail: &str) -> ManifestError {
    ManifestError::Invalid(detail.to_string())
}
pub(super) fn canonical_date(text: &str) -> Result<Date, ManifestError> {
    parse_date(text)
        .filter(|date| date.to_string() == text)
        .ok_or_else(|| invalid("canonical date"))
}
fn schema(version: u32) -> Result<(), ManifestError> {
    if version == STORE_SCHEMA {
        Ok(())
    } else {
        Err(ManifestError::Unsupported(version))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/manifest.rs"]
pub(crate) mod tests;
