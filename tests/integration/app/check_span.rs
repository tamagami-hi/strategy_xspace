use crate::process::run_to_exit;
use crate::span_days::{CONTRACT_ELM, SPAN_FILE, SpanDays};
use serde_json::Value;
use std::fs;

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");
const DAY: &str = "2026-11-04";
const CONDOR: [&str; 8] = [
    "--leg",
    "NIFTY:2026-11-23:24000:CE:-65",
    "--leg",
    "NIFTY:2026-11-23:24000:PE:-65",
    "--leg",
    "NIFTY:2026-11-23:25500:CE:65",
    "--leg",
    "NIFTY:2026-11-23:22500:PE:65",
];

fn check(days: &SpanDays, extra: &[&str]) -> (Option<i32>, Value) {
    let path = days.path().display().to_string();
    let mut args = vec!["check", "span", "--span", &path];
    args.extend_from_slice(extra);
    let output = run_to_exit(BINARY, &args, &[]);
    let report = serde_json::from_slice(&output.stdout).unwrap_or(Value::Null);
    (output.status.code(), report)
}

#[test]
fn a_day_s_files_are_reported_with_their_times_hashes_and_coverage() {
    let days = SpanDays::new();
    days.fixture_day();
    days.span(DAY, "i2", "202611041102", "2026-11-04T11:05", SPAN_FILE);
    let (code, report) = check(&days, &[]);
    assert_eq!(code, Some(0), "{report}");
    let totals = &report["totals"];
    assert_eq!(
        (totals["days"].as_u64(), totals["files"].as_u64()),
        (Some(1), Some(2))
    );
    assert_eq!(
        (totals["refused"].as_u64(), totals["missing"].as_u64()),
        (Some(0), Some(4))
    );
    let day = &report["days"][0];
    assert_eq!(day["date"], DAY);
    assert_eq!(day["partial"], false);
    assert_eq!(day["missing"].as_array().unwrap(), &["i3", "i4", "i5", "s"]);
    let file = &day["files"][1];
    assert_eq!(file["file"], "nsccl.20261104.i2");
    assert_eq!(file["created"], "2026-11-04 11:02");
    assert_eq!(file["zipped"], "2026-11-04 11:05");
    assert_eq!(file["in_force_from"], "2026-11-04 11:06:00");
    assert_eq!(file["underlyings"], 2);
    assert_eq!(file["contracts"], 10);
    assert_eq!(file["sha256"].as_str().unwrap().len(), 64);
    let stored = days.day(DAY).join("nsccl.20261104.i2.spn.zst");
    assert_eq!(file["bytes"], fs::metadata(stored).unwrap().len());
    let elm = day["elm"]["files"].as_array().unwrap();
    assert_eq!(
        elm,
        &["F_AEL_OPT_CONTRACTS_04112026.csv.gz", "ael_04112026.csv"]
    );
    assert!(report["books"].as_array().unwrap().is_empty());
}

#[test]
fn a_refused_file_a_refused_manifest_and_a_missing_one_are_named_and_the_exit_says_so() {
    let days = SpanDays::new();
    days.fixture_day();
    days.span(
        "2026-11-05",
        "i1",
        "202611042225",
        "2026-11-04T22:26",
        SPAN_FILE,
    );
    let damaged = days.day("2026-11-05").join("nsccl.20261105.i1.spn.zst");
    fs::write(&damaged, "not a SPAN file").unwrap();
    fs::create_dir_all(days.day("2026-11-06")).unwrap();
    let (code, report) = check(&days, &[]);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["totals"]["refused"], 2);
    let refused = report["days"][1]["files"][0]["refused"].as_str().unwrap();
    assert!(refused.starts_with("the file's SHA-256 is"), "{refused}");
    let missing = report["days"][1]["missing"].as_array().unwrap();
    assert!(
        missing.contains(&Value::from("F_AEL_OPT_CONTRACTS")),
        "{missing:?}"
    );
    let refused = report["days"][2]["refused"].as_str().unwrap();
    assert!(
        refused.starts_with("2026-11-06/manifest.json: "),
        "{refused}"
    );
}

#[test]
fn a_day_that_cannot_be_read_is_listed_and_named_and_the_others_are_read() {
    let days = SpanDays::new();
    days.fixture_day();
    let path = days.day("2026-11-05");
    std::os::unix::fs::symlink(&path, &path).unwrap();
    let (code, report) = check(&days, &[]);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["totals"]["days"], 2);
    assert_eq!(report["totals"]["files"], 1);
    let refused = report["days"][1]["refused"].as_str().unwrap();
    let expected = "2026-11-05: it could not be read: ";
    assert!(refused.starts_with(expected), "{refused}");
}

#[test]
fn a_book_s_margin_is_printed_scenario_by_scenario() {
    let days = SpanDays::new();
    days.fixture_day();
    let (code, report) = check(&days, &CONDOR);
    assert_eq!(code, Some(0), "{report}");
    let book = &report["books"][0];
    let money = |key: &str| book[key].as_str().unwrap().to_string();
    assert_eq!(money("scan"), "57850.00");
    assert_eq!(money("calendar"), "0.00");
    assert_eq!(money("net_option_value"), "-32175.00");
    assert_eq!(money("span"), "90025.00");
    assert_eq!(money("elm"), "62400.00");
    assert_eq!(money("span_and_elm"), "152425.00");
    assert_eq!(money("underlying_price"), "24000.00");
    let legs = book["legs"].as_array().unwrap();
    assert_eq!(legs.len(), 4);
    assert_eq!(legs[0]["contract"], "NIFTY 2026-11-23 24000 CE");
    assert_eq!(
        (&legs[0]["units"], &legs[0]["price"]),
        (&Value::from(-65), &Value::from("300.00"))
    );
    assert_eq!(legs[0]["composite_delta"], 0.5);
    assert_eq!(legs[1]["elm_percent"], 3.0);
    let tier = &book["tiers"][0];
    assert_eq!(tier["contracts"], "the contracts not expiring on the day");
    assert_eq!(
        (tier["worst_scenario"].as_u64(), tier["worst_loss"].as_str()),
        (Some(12), Some("57850.00"))
    );
    let scenarios = tier["scenarios"].as_array().unwrap();
    assert_eq!(scenarios.len(), 17);
    let words: Vec<&str> = scenarios[12].as_str().unwrap().split_whitespace().collect();
    assert_eq!(
        words,
        [
            "12",
            "price",
            "up",
            "the",
            "whole",
            "range,",
            "volatility",
            "down",
            "136175.00",
            "-64350.00",
            "1625.00",
            "-15600.00",
            "57850.00"
        ]
    );
}

#[test]
fn the_expiring_contracts_of_an_expiry_day_are_a_table_of_their_own() {
    let days = SpanDays::new();
    let one =
        "<scanTiers><tier><tn>1</tn><sPe>20261109</sPe><ePe>20261229</ePe></tier></scanTiers>";
    let two = "<scanTiers><tier><tn>1</tn><sPe>20261109</sPe><ePe>20261109</ePe></tier><tier><tn>2</tn><sPe>20261117</sPe><ePe>20261229</ePe></tier></scanTiers>";
    let text = SPAN_FILE.replace(one, two);
    days.span(
        "2026-11-09",
        "i1",
        "202611082225",
        "2026-11-08T22:26",
        &text,
    );
    days.contract_elm("2026-11-09", CONTRACT_ELM);
    let legs = [
        "--leg",
        "NIFTY:2026-11-09:24000:CE:-65",
        "--leg",
        "NIFTY:2026-11-17:24000:CE:65",
    ];
    let (code, report) = check(&days, &legs);
    assert_eq!(code, Some(0), "{report}");
    let tiers = report["books"][0]["tiers"].as_array().unwrap();
    let worst = |tier: &Value| tier["worst_loss"].as_str().unwrap().to_string();
    assert_eq!(tiers[0]["contracts"], "the contracts expiring on the day");
    assert_eq!(worst(&tiers[0]), "143000.00");
    assert_eq!(worst(&tiers[1]), "16900.00");
    assert_eq!(report["books"][0]["scan"], "159900.00");
}

#[test]
fn a_leg_the_file_does_not_hold_is_named_and_nothing_stands_in() {
    let days = SpanDays::new();
    days.fixture_day();
    let (code, report) = check(&days, &["--leg", "NIFTY:2026-11-23:24050:CE:-65"]);
    assert_eq!(code, Some(1));
    let book = &report["books"][0];
    assert_eq!(
        book["refused"],
        "NIFTY 2026-11-23 24050 CE is not in nsccl.20261104.i1"
    );
    assert_eq!(
        (&book["span"], &book["legs"][0]["price"]),
        (&Value::Null, &Value::Null)
    );
    let (code, report) = check(&days, &["--leg", "SENSEX:2026-11-23:24050:CE:-65"]);
    assert_eq!(code, Some(1));
    assert_eq!(
        report["books"][0]["refused"],
        "SENSEX is not in nsccl.20261104.i1"
    );
}

#[test]
fn a_short_option_with_no_elm_rate_shows_its_span_and_says_so() {
    let days = SpanDays::new();
    days.span(DAY, "i1", "202611032225", "2026-11-03T22:26", SPAN_FILE);
    let (code, report) = check(&days, &["--leg", "NIFTY:2026-11-23:24000:CE:-65"]);
    assert_eq!(code, Some(1));
    let book = &report["books"][0];
    assert_eq!(book["span"], "156000.00");
    assert_eq!(
        (&book["elm"], &book["span_and_elm"]),
        (&Value::Null, &Value::Null)
    );
    assert_eq!(book["refused"], "NIFTY 2026-11-23 24000 CE has no ELM rate");
}

#[test]
fn a_range_and_a_kind_choose_the_files_and_a_partial_day_is_marked() {
    let days = SpanDays::new();
    days.fixture_day();
    for day in ["2026-11-05", "2026-11-06"] {
        days.span(day, "i1", "202611042225", "2026-11-04T22:26", SPAN_FILE);
        days.span(day, "i2", "202611051102", "2026-11-05T11:05", SPAN_FILE);
    }
    let partial = days.path().join("nse").join("2026-11-06.partial");
    fs::rename(days.day("2026-11-06"), partial).unwrap();
    let range = ["--from", "2026-11-05", "--to", "2026-11-06", "--kind", "i2"];
    let (code, report) = check(&days, &range);
    assert_eq!(code, Some(0), "{report}");
    let found = report["days"].as_array().unwrap();
    let dates: Vec<&str> = found
        .iter()
        .map(|day| day["date"].as_str().unwrap())
        .collect();
    assert_eq!(dates, ["2026-11-05", "2026-11-06"]);
    assert_eq!(
        (&found[0]["partial"], &found[1]["partial"]),
        (&Value::from(false), &Value::from(true))
    );
    assert!(
        found
            .iter()
            .all(|day| day["files"].as_array().unwrap().len() == 1)
    );
    assert_eq!(report["kind"], "i2");
    assert_eq!(report["totals"]["partial_days"], 1);
}

#[test]
fn a_folder_with_no_stored_day_is_refused() {
    let days = SpanDays::new();
    let (code, report) = check(&days, &[]);
    assert_eq!((code, report), (Some(1), Value::Null));
    fs::create_dir_all(days.path().join("nse").join("notes")).unwrap();
    let (code, report) = check(&days, &[]);
    assert_eq!(code, Some(1));
    assert_eq!(report["totals"]["days"], 0);
}
