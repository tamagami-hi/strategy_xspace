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

const QUIET: &str = "<a>0.00</a>";
const LOSSES: usize = 16;

fn option(strike: i64, side: &str) -> String {
    let worst = if side == "CE" { 10 } else { 12 };
    let losses: String = (0..LOSSES)
        .map(|at| if at == worst { "<a>-100.00</a>" } else { QUIET })
        .collect();
    let letter = &side[..1];
    let rupees = strike / 100;
    format!(
        "<opt><o>{letter}</o><k>{rupees}.00</k><p>10.00</p>\
         <ra><r>1</r>{losses}<d>0.0000</d></ra></opt>"
    )
}

pub fn nifty_of(expiry: &str, options: &[(i64, &str)]) -> String {
    let found: String = options
        .iter()
        .map(|(strike, side)| option(*strike, side))
        .collect();
    let quiet = QUIET.repeat(LOSSES);
    let expiry = compact(expiry);
    format!(
        "<spanFile><fileFormat>4.00</fileFormat><created>202611032225</created>\
         <pointInTime><date>20261104</date><isSetl>0</isSetl><clearingOrg><exchange>\
         <phyPf><pfCode>NIFTY</pfCode><cvf>1.00</cvf><phy><p>25000.000000</p><cvf>1.00</cvf>\
         <sc>1.00</sc><ra><r>1</r>{quiet}<d>1.0000</d></ra></phy></phyPf>\
         <oopPf><pfCode>NIFTY</pfCode><cvf>1.00</cvf><series><pe>{expiry}</pe><cvf>1.00</cvf>\
         <sc>1.00</sc>{found}</series></oopPf></exchange>\
         <ccDef><cc>NIFTY</cc><scanTiers><tier><sPe>{expiry}</sPe><ePe>{expiry}</ePe></tier>\
         </scanTiers><somTiers><tier><rate><val>0</val></rate></tier></somTiers></ccDef>\
         </clearingOrg></pointInTime></spanFile>"
    )
}

pub fn elm_of(expiry: &str, options: &[(i64, &str)]) -> String {
    let rows = options.iter().map(|(strike, side)| {
        let rupees = strike / 100;
        format!("OPTIDX,NIFTY,{expiry},{rupees},{side},0,2\r\n")
    });
    rows.collect()
}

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
