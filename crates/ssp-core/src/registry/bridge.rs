use super::candles::register_candles;
use super::register::register_archive;
use super::writer::RegistryWriter;
use std::fs;
use std::path::Path;

pub fn still_register(
    archive: &Path,
    candles: Option<&Path>,
    registry: &Path,
) -> Result<(), String> {
    fs::create_dir_all(registry)
        .map_err(|error| format!("could not make {}: {error}", registry.display()))?;
    let mut writer = RegistryWriter::open(registry).map_err(|error| error.to_string())?;
    register_archive(archive, &mut writer).map_err(|error| error.to_string())?;
    if let Some(root) = candles {
        register_candles(root, &mut writer).map_err(|error| error.to_string())?;
    }
    Ok(())
}
