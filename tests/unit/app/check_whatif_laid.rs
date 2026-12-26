use super::*;
use crate::check::REFUSED;
use crate::check_whatif::tests::{COMMIT, Place, admin, passed_as, passing, ran, what_if};
use crate::check_whatif_bent::tests::{bent, report};
use crate::cli_whatif::{Folders, WhatIfArgs};
use ssp_core::candles::calendar::index_days;
use ssp_core::whatif::laid::LaidOn;
use ssp_core::whatif::rule::ChosenRule;
use std::fs;
use std::path::PathBuf;

fn finnifty() -> PathBuf {
    let fixtures = what_if();
    fixtures.parent().unwrap().join("LAID")
}

fn both_rules(place: &Place) {
    passing(place);
    report(place);
    let (code, said) = bent(place, "bent", "chosen/rule.json");
    assert_eq!(code, COMPLETE, "{said}");
    passed_as(place, "bent");
    let days = index_days(&finnifty(), "FINNIFTY").unwrap().days;
    let held: Vec<String> = days.iter().map(|day| day.date.to_string()).collect();
    let first = days[0].date;
    let every = std::iter::successors(Some(first), |date| date.next_day());
    let shut = every
        .take_while(|date| *date < days[days.len() - 1].date)
        .filter(|date| !held.contains(&date.to_string()))
        .map(|date| json!({"id": 1, "date": date.to_string(), "exchange": "NSE"}));
    let mut rows = admin("2010-01-01");
    rows["exchange_holidays"] = Value::Array(shut.collect());
    fs::write(place.path("finnifty.json"), rows.to_string()).unwrap();
}

fn args(place: &Place, out: &str, on: LaidOn) -> LaidArgs {
    let folders = place.folders(out, 1);
    LaidArgs {
        folders: match on {
            LaidOn::Banknifty => folders,
            LaidOn::Finnifty => Folders {
                candles: finnifty(),
                admin: place.path("finnifty.json"),
                ..folders
            },
        },
        on,
        rule: place.path("chosen/rule.json"),
        new_rule: place.path("bent/rule.json"),
        count: false,
    }
}

fn laid_on(args: LaidArgs) -> (u8, Value) {
    ran(&WhatIfArgs::Laid(args))
}

#[test]
fn banknifty_is_read_by_nifty_s_two_rules_on_its_own_clock_and_opens_no_lock() {
    let place = Place::new();
    both_rules(&place);
    let (code, said) = laid_on(args(&place, "bank", LaidOn::Banknifty));
    assert_eq!(code, COMPLETE, "{said}");
    assert_eq!(
        place.listed("bank"),
        ["days.csv", "laid.csv", "laid.json", "time.csv"]
    );
    let report = place.json("bank/laid.json");
    assert_eq!(report["commit"], COMMIT);
    assert_eq!(
        (&report["underlying"], &report["clock_made_from"]),
        (&json!("BANKNIFTY"), &json!("BANKNIFTY"))
    );
    assert_eq!(report["rules"]["made_on"], "NIFTY");
    assert_eq!(report["clock"]["days"], 12);
    let days = &report["judged"]["days"];
    assert_eq!(
        (&days["first"], &days["last"], &days["weeks"]),
        (&json!("2021-01-06"), &json!("2021-01-07"), &json!(1))
    );
    assert_eq!(days["nifty_has_their_expiry"], 2, "{days}");
    assert_eq!(
        report["left_out"],
        json!([{"reason": "day_not_held", "days": 3, "first": "2021-01-01",
                "last": "2021-01-05", "dates": ["2021-01-01", "2021-01-04", "2021-01-05"]},
               {"reason": "no_rule_for_its_year", "days": 2, "first": "2020-12-30",
                "last": "2020-12-31", "dates": ["2020-12-30", "2020-12-31"]}]),
        "three days hold the index alone, and NIFTY made no rule for 2020 here"
    );
    let judging = &report["days_before_a_price_is_read"]["judging"];
    assert_eq!(judging, days);
    assert_eq!(said["answer"], report["answer"]);
    let words = [json!("stopped"), json!("not_stopped"), json!("not_read")];
    assert!(words.contains(&report["answer"]), "{}", report["answer"]);
    let of = |name: &str| {
        let bytes = fs::read(place.path(name)).unwrap();
        ssp_core::whatif::lock::sha256_hex(&bytes)
    };
    assert_eq!(report["rules"]["today"]["sha256"], *of("chosen/rule.json"));
    assert_eq!(report["rules"]["new"]["sha256"], *of("bent/rule.json"));
    assert_eq!(report["rules"]["new"]["bends_sha256"], *of("bend.json"));
    assert_eq!(report["admin_rows_are_the_rule_s"], true);
    let rows = report["judged"]["single_predictions"]["rows"].as_array();
    let options = |row: &Value| row["options"].as_u64().unwrap();
    assert!(rows.unwrap().iter().map(options).sum::<u64>() > 0);
}

#[test]
fn finnifty_s_days_left_go_by_its_own_expiry_and_its_days_before_19_october_2022_never_judge() {
    let place = Place::new();
    both_rules(&place);
    let (code, said) = laid_on(args(&place, "fin", LaidOn::Finnifty));
    assert_eq!(code, COMPLETE, "{said}");
    let report = place.json("fin/laid.json");
    assert_eq!(report["clock_made_from"], "FINNIFTY");
    let judged = &report["judged"]["days"];
    assert_eq!(
        (&judged["first"], &judged["last"]),
        (&json!("2022-10-31"), &json!("2022-11-01"))
    );
    assert_eq!(judged["with_an_expiry_of_their_own"], 2, "{judged}");
    let before = &report["shown"]["before_it_judges"];
    let days = &before["days"];
    assert_eq!(
        (&days["first"], &days["last"]),
        (&json!("2022-10-17"), &json!("2022-10-18"))
    );
    assert_eq!(days["not_known_whether_nifty_has_it"], 2);
    assert_eq!(before.get("answer"), None);
    assert_eq!(report["shown"]["after_it_judged"], Value::Null);
    let text = fs::read_to_string(place.path("fin/laid.csv")).unwrap();
    let starts = |of: &str| text.lines().filter(|line| line.starts_with(of)).count();
    assert!(starts("2022-10-31,2022-11-01,1,2022-11-03,true,") > 0);
    assert!(starts("2022-11-01,2022-11-01,0,2022-11-03,true,") > 0);
    assert!(starts("2022-10-18,2022-10-18,0,,false,") > 0);
    assert_eq!(starts("2024-"), 0, "a locked day");
    assert_eq!(report["admin_rows_are_the_rule_s"], false);
}

#[test]
fn the_days_are_counted_without_a_price_being_read() {
    let place = Place::new();
    both_rules(&place);
    let root = tempfile::tempdir().unwrap();
    let copied = root.path().join("candles");
    copy(&finnifty(), &copied);
    keep_the_headers_alone(&copied.join("1MIN/CHAIN/NSE"));
    let whole = args(&place, "whole", LaidOn::Finnifty);
    assert_eq!(laid_on(whole.clone()).0, COMPLETE);
    let count = |out: &str| LaidArgs {
        folders: Folders {
            candles: copied.clone(),
            out: place.path(out),
            ..whole.folders.clone()
        },
        count: true,
        ..whole.clone()
    };
    let read = LaidArgs {
        count: false,
        ..count("read")
    };
    assert_eq!(laid_on(read).1["answer"], "not_read", "no price is there");
    let (code, said) = laid_on(count("count"));
    assert_eq!(code, COMPLETE, "{said}");
    assert_eq!(place.listed("count"), ["count.json"]);
    let told = place.json("count/count.json");
    let days = "days_before_a_price_is_read";
    assert_eq!(told[days], place.json("whole/laid.json")[days]);
    assert_eq!(told[days]["judging"]["expiry_days"], 1);
    assert_eq!((said.get("answer"), told.get("answer")), (None, None));
    let vix = copied.join("1MIN/INDEX/NSE/INDIAVIX/2022/2022-10-28.bin.zst");
    fs::remove_file(vix).unwrap();
    assert_eq!(laid_on(count("less")).0, COMPLETE);
    let less = place.json("less/count.json");
    assert_eq!(less[days]["judging"]["days_before"], 0);
    let left_out = less["left_out"].as_array().unwrap();
    let blind = left_out.iter().find(|row| row["reason"] == "no_vix");
    assert_eq!(blind.unwrap()["dates"], json!(["2022-10-31"]));
}

fn keep_the_headers_alone(folder: &std::path::Path) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            keep_the_headers_alone(&path);
            continue;
        }
        let raw = zstd::decode_all(fs::read(&path).unwrap().as_slice()).unwrap();
        let header = 4 + u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
        assert!(raw.len() > header);
        fs::write(path, zstd::encode_all(&raw[..header], 1).unwrap()).unwrap();
    }
}

fn copy(from: &std::path::Path, to: &std::path::Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let to = to.join(entry.file_name());
        match entry.file_type().unwrap().is_dir() {
            true => copy(&entry.path(), &to),
            false => drop(fs::copy(entry.path(), to).unwrap()),
        }
    }
}

#[test]
fn one_thread_and_three_lay_the_same_bytes() {
    let place = Place::new();
    both_rules(&place);
    let one = args(&place, "one", LaidOn::Finnifty);
    let three = LaidArgs {
        folders: Folders {
            out: place.path("three"),
            threads: 3,
            ..one.folders.clone()
        },
        ..one.clone()
    };
    assert_eq!((laid_on(one).0, laid_on(three).0), (COMPLETE, COMPLETE));
    for name in place.listed("one") {
        let read = |folder: &str| fs::read(place.path(folder).join(&name)).unwrap();
        assert!(read("one") == read("three"), "{name}");
    }
}

#[test]
fn rules_of_another_index_or_the_wrong_way_round_lay_nothing() {
    let place = Place::new();
    both_rules(&place);
    let asked = args(&place, "laid", LaidOn::Banknifty);
    let turned = LaidArgs {
        rule: asked.new_rule.clone(),
        new_rule: asked.rule.clone(),
        ..asked.clone()
    };
    let refused = |args: &LaidArgs| {
        let least = crate::check_whatif::tests::small();
        let refused = laid(args, &least).unwrap_err();
        assert_eq!(laid_on(args.clone()), (REFUSED, Value::Null));
        assert!(!place.path("laid").exists());
        refused
    };
    assert!(refused(&turned).contains("today's rule bends already"));
    let path = place.path("chosen/rule.json");
    let mut elsewhere = ChosenRule::read(&path).unwrap();
    elsewhere.made_on = "BANKNIFTY".to_string();
    elsewhere.write(&path).unwrap();
    let said = refused(&asked);
    assert!(said.contains("a rule was made on BANKNIFTY"), "{said}");
}
