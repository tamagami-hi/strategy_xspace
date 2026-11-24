use ssp_core::margin::rows::{FileUsed, MarginRecord, MarginRow};
use time::Date;
use time::macros::date;

const PEAK: i64 = 1_791_781_500_000;
const DAY_MS: i64 = 86_400_000;
const BEGIN: &str = "nsccl.20261012.i1";
const CONTRACTS: &str = "F_AEL_OPT_CONTRACTS_12102026.csv.gz";

fn known(date: Date, span: i64, premium: i64, peak_ts: i64) -> MarginRow {
    let elm = 6_240_000;
    MarginRow {
        date,
        span: Some(span),
        elm: Some(elm),
        premium: Some(premium),
        m_t: Some(span + elm + premium),
        peak_ts: Some(peak_ts),
        files: format!("{CONTRACTS}, {BEGIN}"),
        prior_eod: false,
        partial: false,
        carries_long_option: false,
        excludes: None,
        unknown_reason: None,
        unknown_detail: None,
    }
}

pub fn days() -> Vec<MarginRow> {
    let first = MarginRow {
        prior_eod: true,
        excludes: Some("delivery_margin".to_string()),
        ..known(date!(2026 - 10 - 12), 9_002_500, 0, PEAK)
    };
    let second = MarginRow {
        partial: true,
        carries_long_option: true,
        ..known(date!(2026 - 10 - 13), 6_000_000_000, 500_000, PEAK + DAY_MS)
    };
    let unknown = MarginRow {
        span: None,
        elm: None,
        m_t: None,
        peak_ts: None,
        unknown_reason: Some("contract_missing, no_elm".to_string()),
        unknown_detail: Some(
            "NIFTY 2026-10-27 24050 CE is not in nsccl.20261015.i1; \
             NIFTY 2026-10-27 24000 CE has no exposure margin rate"
                .to_string(),
        ),
        ..known(date!(2026 - 10 - 15), 0, 0, PEAK)
    };
    vec![first, second, unknown]
}

pub fn record() -> MarginRecord {
    let words = |names: &[&str]| names.iter().map(|name| name.to_string()).collect();
    let file = |name: &str, sha256: Option<&str>, days| FileUsed {
        file: name.to_string(),
        sha256: sha256.map(str::to_string),
        days,
        partial: name == BEGIN,
    };
    MarginRecord {
        view: "base".to_string(),
        underlying: "NIFTY".to_string(),
        exchange: "NSE".to_string(),
        days_held: 3,
        days_unknown: 1,
        days_lost: 0,
        files: vec![
            file(CONTRACTS, Some("9f8e"), 3),
            file(BEGIN, Some("1a2b"), 2),
            file("nsccl.20261015.i1", None, 1),
        ],
        decisions: words(&[
            "ANA-14", "ANA-15", "ANA-16", "ANA-17", "ANA-18", "ANA-22", "ANA-23", "ANA-24",
            "ANA-26",
        ]),
        open_questions: words(&["Q-69", "Q-70", "Q-71"]),
        not_modelled: words(&["delivery margin", "ad hoc margin"]),
        ssp_core_version: "0.1.0".to_string(),
    }
}
