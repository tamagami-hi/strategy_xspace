use super::{FileUsed, MARGIN_FILE, MarginRecord, MarginRow};
use crate::margin::day::{FileRead, MarginDay};
use crate::margin::unknown::Unknown;
use crate::margin::walk::Walked;
use crate::results::json::{read_json, write_json};
use crate::results::table::{Table, read_table, write_table};
use std::collections::BTreeSet;
use time::Date;
use time::macros::date;

const PEAK: u64 = 1_793_683_800;

fn file(name: &str) -> FileRead {
    FileRead {
        file: name.to_string(),
        sha256: Some(format!("sha of {name}")),
        partial: name.starts_with("nsccl"),
    }
}

fn known(date: Date) -> MarginDay {
    MarginDay {
        date,
        span: Some(9_002_500),
        elm: Some(6_240_000),
        premium: Some(0),
        m_t: Some(15_242_500),
        peak_second: Some(PEAK),
        files: BTreeSet::from([file("nsccl.20261104.i1"), file("ael_04112026.csv")]),
        prior_eod: true,
        partial: false,
        carries_long_option: true,
        excludes_delivery_margin: true,
        unknown: BTreeSet::new(),
    }
}

fn unknown(date: Date) -> MarginDay {
    let missing = |strike: &str| Unknown::ContractMissing {
        contract: format!("NIFTY 2026-11-23 {strike} CE"),
        file: "nsccl.20261104.i1".to_string(),
    };
    MarginDay {
        span: None,
        elm: None,
        m_t: None,
        peak_second: None,
        files: BTreeSet::from([file("nsccl.20261104.i1")]),
        prior_eod: false,
        partial: true,
        carries_long_option: false,
        excludes_delivery_margin: false,
        unknown: BTreeSet::from([
            missing("24050"),
            missing("24100"),
            Unknown::NoElm {
                contract: "NIFTY 2026-11-23 24000 CE".to_string(),
            },
        ]),
        ..known(date)
    }
}

#[test]
fn a_known_day_s_row_holds_its_peak_s_parts_its_moment_and_its_files() {
    let row = MarginRow::from(&known(date!(2026 - 11 - 04)));
    let parts = [row.span, row.elm, row.premium, row.m_t];
    assert_eq!(parts, [9_002_500, 6_240_000, 0, 15_242_500].map(Some));
    assert_eq!(row.peak_ts, Some(1_793_683_800_000));
    assert_eq!(row.files, "ael_04112026.csv, nsccl.20261104.i1");
    let marks = [row.prior_eod, row.partial, row.carries_long_option];
    assert_eq!(marks, [true, false, true]);
    assert_eq!(row.excludes.as_deref(), Some("delivery_margin"));
    assert_eq!((row.unknown_reason, row.unknown_detail), (None, None));
}

#[test]
fn an_unknown_day_s_row_names_each_reason_once_and_every_detail() {
    let row = MarginRow::from(&unknown(date!(2026 - 11 - 04)));
    assert_eq!((row.span, row.m_t, row.peak_ts), (None, None, None));
    assert_eq!(row.premium, Some(0));
    assert_eq!(
        row.unknown_reason.as_deref(),
        Some("contract_missing, no_elm")
    );
    assert_eq!(
        row.unknown_detail.as_deref(),
        Some(
            "NIFTY 2026-11-23 24050 CE is not in nsccl.20261104.i1; \
             NIFTY 2026-11-23 24100 CE is not in nsccl.20261104.i1; \
             NIFTY 2026-11-23 24000 CE has no exposure margin rate"
        )
    );
    let marks = [row.prior_eod, row.partial, row.carries_long_option];
    assert_eq!(marks, [false, true, false]);
    assert_eq!(row.excludes, None);
}

#[test]
fn every_row_reads_back_as_it_was_written() {
    let rows = [
        MarginRow::from(&known(date!(2026 - 11 - 04))),
        MarginRow::from(&unknown(date!(2026 - 11 - 05))),
    ];
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(MARGIN_FILE);
    write_table(&path, &rows).unwrap();
    assert_eq!(read_table::<MarginRow>(&path).unwrap(), rows);
    let fields = MarginRow::fields();
    let names: Vec<&str> = fields.iter().map(|field| field.name().as_str()).collect();
    assert_eq!(
        names,
        [
            "date",
            "span",
            "elm",
            "premium",
            "m_t",
            "peak_ts",
            "files",
            "prior_eod",
            "partial",
            "carries_long_option",
            "excludes",
            "unknown_reason",
            "unknown_detail"
        ]
    );
}

#[test]
fn the_record_counts_the_days_and_names_each_file_with_its_hash_and_its_days() {
    let walked = Walked {
        days: vec![
            known(date!(2026 - 11 - 04)),
            unknown(date!(2026 - 11 - 05)),
            known(date!(2026 - 11 - 06)),
        ],
        lost: 2,
    };
    let record = MarginRecord::of("base", "NIFTY", "NSE", &walked);
    let counts = (record.days_held, record.days_unknown, record.days_lost);
    assert_eq!(counts, (3, 1, 2));
    let used = |name: &str, days| FileUsed {
        file: name.to_string(),
        sha256: Some(format!("sha of {name}")),
        days,
        partial: name.starts_with("nsccl"),
    };
    assert_eq!(
        record.files,
        [used("ael_04112026.csv", 2), used("nsccl.20261104.i1", 3)]
    );
    assert_eq!(
        record.decisions,
        [
            "ANA-14", "ANA-15", "ANA-16", "ANA-17", "ANA-18", "ANA-22", "ANA-23", "ANA-24",
            "ANA-26"
        ]
    );
    assert_eq!(record.open_questions, ["Q-69", "Q-70", "Q-71"]);
    assert_eq!(record.not_modelled.len(), 6);
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("margin.json");
    write_json(&path, &record).unwrap();
    assert_eq!(read_json::<MarginRecord>(&path).unwrap(), record);
}
