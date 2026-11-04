use super::manifest::{Artifact, ManifestError, Provenance, invalid};
use super::manifest_fs::{joined, regular, root};
use crate::archive::layout::{SegmentFile, parse_day_file_name};
use crate::archive::segment::SegmentScan;
use aws_lc_rs::digest::{Context, SHA256};
use std::collections::BTreeMap;
use std::fs::{self, File, Metadata};
use std::io::{Read, Write};
use std::path::Path;
use std::time::UNIX_EPOCH;

pub(crate) fn modified_ns(metadata: &Metadata) -> Result<u64, ManifestError> {
    let duration = metadata
        .modified()?
        .duration_since(UNIX_EPOCH)
        .map_err(|_| invalid("mtime before Unix epoch"))?;
    u64::try_from(duration.as_nanos()).map_err(|_| invalid("mtime exceeds u64 nanoseconds"))
}

pub(super) fn stream(
    mut reader: impl Read,
    mut writer: impl Write,
) -> Result<Artifact, ManifestError> {
    let mut hash = Context::new(&SHA256);
    let mut buffer = [0u8; 64 * 1024];
    let mut bytes = 0u64;
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        writer.write_all(&buffer[..count])?;
        hash.update(&buffer[..count]);
        bytes = bytes
            .checked_add(count as u64)
            .ok_or_else(|| invalid("file length overflow"))?;
    }
    let digest = hash.finish();
    let mut sha256 = [0; 32];
    sha256.copy_from_slice(digest.as_ref());
    Ok(Artifact {
        bytes,
        sha256,
        extra: BTreeMap::new(),
    })
}

#[derive(Default)]
struct RawCrc(u32);

impl Write for RawCrc {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0 = crc32c::crc32c_append(self.0, bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct Compressed<'a> {
    file: File,
    hash: &'a mut Context,
    bytes: &'a mut u64,
}
impl Read for Compressed<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let count = self.file.read(buffer)?;
        self.hash.update(&buffer[..count]);
        *self.bytes = self
            .bytes
            .checked_add(count as u64)
            .ok_or_else(|| std::io::Error::other("compressed length overflow"))?;
        Ok(count)
    }
}

pub(super) fn artifact(path: &Path) -> Result<Artifact, ManifestError> {
    regular(path)?;
    stream(File::open(path)?, std::io::sink())
}

impl Provenance {
    pub fn capture<H>(
        archive: &Path,
        file: &SegmentFile,
        scan: &SegmentScan<H>,
    ) -> Result<Self, ManifestError> {
        let archive = root(archive)?;
        let path = joined(&archive, Path::new(&file.relative))?;
        regular(&path)?;
        if scan.error.is_some()
            || scan.relative != file.relative
            || fs::canonicalize(&file.path)? != path
            || file
                .relative
                .rsplit('/')
                .next()
                .and_then(parse_day_file_name)
                .is_none()
        {
            return Err(invalid("refused or foreign source scan"));
        }
        let schema_version = scan
            .schema_version
            .ok_or_else(|| invalid("source scan has no schema"))?;
        let before = fs::metadata(&path)?;
        let mut compressed_hash = Context::new(&SHA256);
        let mut compressed_bytes = 0;
        let mut raw_crc = RawCrc::default();
        let raw = stream(
            zstd::stream::read::Decoder::new(Compressed {
                file: File::open(&path)?,
                hash: &mut compressed_hash,
                bytes: &mut compressed_bytes,
            })?,
            &mut raw_crc,
        )?;
        let digest = compressed_hash.finish();
        let mut compressed_sha256 = [0; 32];
        compressed_sha256.copy_from_slice(digest.as_ref());
        let after = fs::metadata(&path)?;
        let modified_ns = modified_ns(&before)?;
        if before.len() != after.len()
            || modified_ns != super::provenance::modified_ns(&after)?
            || compressed_bytes != scan.compressed_bytes
            || raw.bytes != scan.raw_bytes
            || raw_crc.0 != scan.fingerprint
        {
            return Err(ManifestError::Changed(file.relative.clone()));
        }
        let provenance = Self {
            relative: file.relative.clone(),
            schema_version,
            bytes: compressed_bytes,
            modified_ns,
            compressed_sha256,
            raw_sha256: raw.sha256,
            valid_frames: scan.valid_frames(),
            refused_frames: scan.refused_frames(),
            extra: BTreeMap::new(),
        };
        if !provenance.matches_scan(scan) {
            return Err(invalid("source scan disagreement"));
        }
        Ok(provenance)
    }
    pub fn matches_scan<H>(&self, scan: &SegmentScan<H>) -> bool {
        scan.error.is_none()
            && self.relative == scan.relative
            && Some(self.schema_version) == scan.schema_version
            && self.bytes == scan.compressed_bytes
            && self.valid_frames == scan.valid_frames()
            && self.refused_frames == scan.refused_frames()
    }
    pub(super) fn verify_stat(&self, archive: &Path) -> Result<(), ManifestError> {
        let path = joined(archive, Path::new(&self.relative))?;
        regular(&path)?;
        let metadata = fs::metadata(&path)?;
        if metadata.len() != self.bytes || modified_ns(&metadata)? != self.modified_ns {
            return Err(ManifestError::Changed(self.relative.clone()));
        }
        Ok(())
    }
    pub fn verify(&self, archive: &Path) -> Result<(), ManifestError> {
        let archive = root(archive)?;
        let path = joined(&archive, Path::new(&self.relative))?;
        regular(&path)?;
        let before = fs::metadata(&path)?;
        if before.len() != self.bytes || modified_ns(&before)? != self.modified_ns {
            return Err(ManifestError::Changed(self.relative.clone()));
        }
        let compressed = artifact(&path)?;
        let after = fs::metadata(&path)?;
        if compressed.bytes != self.bytes
            || compressed.sha256 != self.compressed_sha256
            || after.len() != self.bytes
            || modified_ns(&after)? != self.modified_ns
        {
            return Err(ManifestError::Changed(self.relative.clone()));
        }
        Ok(())
    }
}
