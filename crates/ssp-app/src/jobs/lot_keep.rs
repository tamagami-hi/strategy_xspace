use crate::db::lot_days::LotRow;
use crate::jobs::lot_days::hex;
use crate::jobs::lot_master::{Master, read_master};
use aws_lc_rs::digest::{Context, SHA256};
use ssp_core::tables::InstrumentKind;
use std::fs::{self, File};
use std::io::{self, BufReader, Read};
use std::path::Path;

const KEPT_LEVEL: i32 = 9;
const CHUNK: usize = 1 << 16;

pub struct Downloaded {
    pub master: Master,
    pub sha256: String,
    pub kept: Result<(), String>,
}

fn text(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn sha256_of(source: &Path) -> io::Result<String> {
    let mut reader = File::open(source)?;
    let mut hashed = Context::new(&SHA256);
    let mut chunk = vec![0; CHUNK];
    loop {
        let read = reader.read(&mut chunk)?;
        if read == 0 {
            return Ok(hex(&hashed.finish()));
        }
        hashed.update(&chunk[..read]);
    }
}

fn compress(source: &Path, partial: &Path, kept: &Path) -> io::Result<()> {
    if let Some(folder) = kept.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut reader = File::open(source)?;
    let mut encoder = zstd::Encoder::new(File::create(partial)?, KEPT_LEVEL)?;
    io::copy(&mut reader, &mut encoder)?;
    encoder.finish()?.sync_all()?;
    fs::rename(partial, kept)
}

pub fn keep(source: &Path, kept: &Path) -> Result<(), String> {
    let partial = kept.with_extension("zst.partial");
    compress(source, &partial, kept).map_err(|error| {
        if let Err(left) = fs::remove_file(&partial)
            && left.kind() != io::ErrorKind::NotFound
        {
            tracing::warn!("lot_refresh: {} stayed: {left}", partial.display());
        }
        format!("{}: {error}", kept.display())
    })
}

pub fn read_and_keep(source: &Path, kept: &Path) -> Result<Downloaded, String> {
    let file = File::open(source).map_err(text)?;
    let master = read_master(BufReader::new(file)).map_err(text)?;
    let sha256 = sha256_of(source).map_err(text)?;
    Ok(Downloaded {
        master,
        sha256,
        kept: keep(source, kept),
    })
}

pub fn dhan_rows(master: &Master) -> Vec<LotRow> {
    let contracts = master.contracts.iter().map(|(contract, lot)| LotRow {
        underlying: contract.underlying.clone(),
        kind: contract.kind,
        expiry: Some(contract.expiry),
        lot: *lot,
    });
    let equities = master.equities.iter().map(|(stock, lot)| LotRow {
        underlying: stock.clone(),
        kind: InstrumentKind::Equity,
        expiry: None,
        lot: *lot,
    });
    contracts.chain(equities).collect()
}
