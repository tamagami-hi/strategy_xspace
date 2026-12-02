use crate::db::lot_days::LotRow;
use crate::jobs::lot_days::hex;
use crate::jobs::lot_master::{Master, read_master};
use aws_lc_rs::digest::{Context, SHA256};
use ssp_core::tables::InstrumentKind;
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::io::{BufReader, Read, Write};
use std::path::Path;

const KEPT_LEVEL: i32 = 9;
const CHUNK: usize = 1 << 16;

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

pub fn keep(source: &Path, kept: &Path) -> Result<String, String> {
    if let Some(folder) = kept.parent() {
        fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    }
    let partial = kept.with_extension("zst.partial");
    let mut reader = File::open(source).map_err(text)?;
    let mut encoder =
        zstd::Encoder::new(File::create(&partial).map_err(text)?, KEPT_LEVEL).map_err(text)?;
    let mut hashed = Context::new(&SHA256);
    let mut chunk = vec![0; CHUNK];
    loop {
        let read = reader.read(&mut chunk).map_err(text)?;
        if read == 0 {
            break;
        }
        hashed.update(&chunk[..read]);
        encoder.write_all(&chunk[..read]).map_err(text)?;
    }
    encoder.finish().map_err(text)?.sync_all().map_err(text)?;
    fs::rename(&partial, kept).map_err(|error| format!("{}: {error}", kept.display()))?;
    Ok(hex(&hashed.finish()))
}

pub fn read_and_keep(source: &Path, kept: &Path) -> Result<(Master, String), String> {
    let file = File::open(source).map_err(text)?;
    let master = read_master(BufReader::new(file)).map_err(text)?;
    let sha256 = keep(source, kept)?;
    Ok((master, sha256))
}

pub fn dhan_rows(master: &Master, held: &BTreeSet<String>) -> Vec<LotRow> {
    let contracts = master
        .contracts
        .iter()
        .filter(|(contract, _)| held.contains(&contract.underlying))
        .map(|(contract, lot)| LotRow {
            underlying: contract.underlying.clone(),
            kind: contract.kind,
            expiry: Some(contract.expiry),
            lot: *lot,
        });
    let equities = master
        .equities
        .iter()
        .filter(|(stock, _)| held.contains(*stock))
        .map(|(stock, lot)| LotRow {
            underlying: stock.clone(),
            kind: InstrumentKind::Equity,
            expiry: None,
            lot: *lot,
        });
    contracts.chain(equities).collect()
}
