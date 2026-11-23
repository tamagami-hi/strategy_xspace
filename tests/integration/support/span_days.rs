use aws_lc_rs::digest::{SHA256, digest};
use flate2::Compression;
use flate2::write::GzEncoder;
use serde_json::{Value, json};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

pub const SPAN_FILE: &str = include_str!("../../fixtures/margin/nsccl.20261104.i1.spn");
pub const CONTRACT_ELM: &str =
    include_str!("../../fixtures/margin/F_AEL_OPT_CONTRACTS_04112026.csv");
pub const STOCK_ELM: &str = include_str!("../../fixtures/margin/ael_04112026.csv");

pub struct SpanDays {
    root: TempDir,
}

fn hex(bytes: &[u8]) -> String {
    let digest = digest(&SHA256, bytes);
    digest.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

fn compact(date: &str) -> String {
    date.replace('-', "")
}

fn indian(date: &str) -> String {
    let parts: Vec<&str> = date.split('-').rev().collect();
    parts.concat()
}

fn zipped(text: &str) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(text.as_bytes()).unwrap();
    encoder.finish().unwrap()
}

impl SpanDays {
    pub fn new() -> Self {
        Self {
            root: tempfile::tempdir().unwrap(),
        }
    }

    pub fn path(&self) -> &Path {
        self.root.path()
    }

    pub fn day(&self, date: &str) -> PathBuf {
        self.path().join("nse").join(date)
    }

    fn kept(&self, date: &str, name: &str, bytes: &[u8], zipped_at: Option<&str>) {
        fs::create_dir_all(self.day(date)).unwrap();
        fs::write(self.day(date).join(name), bytes).unwrap();
        let manifest = self.day(date).join("manifest.json");
        let mut held: Value = match fs::read(&manifest) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap(),
            Err(_) => json!({ "date": date, "missing": [], "files": [] }),
        };
        let mut entry = json!({ "file": name, "sha256": hex(bytes) });
        if let Some(zipped_at) = zipped_at {
            entry["zippedAt"] = json!(zipped_at);
        }
        held["files"].as_array_mut().unwrap().push(entry);
        fs::write(manifest, held.to_string()).unwrap();
    }

    pub fn span(&self, date: &str, kind: &str, created: &str, zipped_at: &str, text: &str) {
        let settlement = u8::from(kind == "s");
        let text = text
            .replace("<date>20261104<", &format!("<date>{}<", compact(date)))
            .replace("<created>202611032225<", &format!("<created>{created}<"))
            .replace("<isSetl>0<", &format!("<isSetl>{settlement}<"));
        let name = format!("nsccl.{}.{kind}.spn.zst", compact(date));
        let bytes = zstd::encode_all(text.as_bytes(), 3).unwrap();
        self.kept(date, &name, &bytes, Some(zipped_at));
    }

    pub fn contract_elm(&self, date: &str, text: &str) {
        let name = format!("F_AEL_OPT_CONTRACTS_{}.csv.gz", indian(date));
        self.kept(date, &name, &zipped(text), None);
    }

    pub fn stock_elm(&self, date: &str, heading: &str) {
        let name = format!("ael_{}.csv", indian(date));
        let text = STOCK_ELM.replace("04-Nov-2026", heading);
        self.kept(date, &name, text.as_bytes(), None);
    }

    pub fn fixture_day(&self) {
        let date = "2026-11-04";
        self.span(date, "i1", "202611032225", "2026-11-03T22:26", SPAN_FILE);
        self.contract_elm(date, CONTRACT_ELM);
        self.stock_elm(date, "04-Nov-2026");
    }
}
