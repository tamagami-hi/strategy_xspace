use super::*;
use crate::check_whatif::tests::{COMMIT, Place, passing, ran, small};
use crate::cli::UsageError;
use crate::cli_whatif::{WhatIfArgs, parse_whatif};
use ssp_core::whatif::lock::sha256_hex;
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

pub(crate) fn asked(place: &Place, out: &str, threads: usize) -> LaterArgs {
    LaterArgs {
        folders: place.folders(out, threads),
        rule: place.path("chosen/rule.json"),
        finer: false,
        ceiling: false,
    }
}

#[test]
fn the_days_with_2_or_more_left_are_told_by_group_beside_the_rule_named_and_judge_nothing() {
    let place = Place::new();
    passing(&place);
    let (code, said) = ran(&WhatIfArgs::Later(asked(&place, "later", 1)));
    assert_eq!(code, 0, "{said}");
    assert_eq!(place.listed("later"), ["later.json"]);
    let report = place.json("later/later.json");
    assert_eq!(
        (&report["commit"], &report["judges"]),
        (&json!(COMMIT), &json!(false))
    );
    let rule = fs::read(place.path("chosen/rule.json")).unwrap();
    assert_eq!(report["rule"]["sha256"], *sha256_hex(&rule));
    let days = |name: &str| report["groups"][name]["days"].clone();
    assert_eq!(
        ["2", "3", "4_or_more", "2_or_more"].map(days),
        [1, 0, 0, 1].map(|days| json!(days))
    );
    assert_eq!(said["days"], 1);
    assert_eq!(said["to_be_judged"], report["to_be_judged"]);
    assert_eq!(said["to_be_judged"], "2_or_more_together");
    let two = &report["groups"]["2"];
    let numbers = two["numbers"]["its_own"].as_array().unwrap();
    assert!(!numbers.is_empty());
    assert!(numbers.iter().all(|row| row["group"] == "2_or_more"));
    let mut days_behind: BTreeMap<i64, u64> = BTreeMap::new();
    for row in numbers {
        let days = days_behind
            .entry(row["year"].as_i64().unwrap())
            .or_default();
        *days = (*days).max(row["days"].as_u64().unwrap());
    }
    assert_eq!(
        days_behind,
        BTreeMap::from([(2021, 1), (2022, 2)]),
        "each year is made from the days before it"
    );
    let each = two["numbers"]["each_its_own"].as_array().unwrap();
    assert!(each.iter().all(|row| row["bend"].is_object()), "{each:?}");
    assert_eq!(each.len(), numbers.len());
    let one = two["numbers"]["one_line"].as_array().unwrap();
    assert!(one.iter().all(|row| row["bend"].is_null()), "{one:?}");
    let smiles = report["the_usual_smile"]["each"].as_array().unwrap();
    let smiles: Vec<_> = smiles
        .iter()
        .map(|row| (&row["year"], &row["group"]))
        .collect();
    assert!(smiles.contains(&(&json!(2021), &json!("2"))), "{smiles:?}");
    let second = "the_second_line";
    assert_eq!(
        (&said[second], report[second].is_object()),
        (&report[second], true)
    );
    let left_out = report["left_out"].as_array().unwrap();
    let no_rule = left_out
        .iter()
        .find(|row| row["reason"] == NO_RULE)
        .unwrap();
    assert!(no_rule["dates"].to_string().contains("2020-12-29"));
    let year = |row: &&Value| row["first"].as_str().unwrap().starts_with("2024");
    assert!(
        !left_out.iter().any(|row| year(&row)),
        "no locked day is named"
    );
    let bend = &report["the_bend"]["each"][1];
    assert_eq!(
        (&bend["days_left"], &bend["by_day"]["days"]),
        (&json!("2"), &json!(1))
    );
    assert_eq!(bend["over_the_night"]["days"], 1);

    let rows = place.json("chosen/measure.json")["errors"].clone();
    let own = rows.as_array().unwrap().iter();
    let own = own.filter(|row| row["by"] == "group" && row["of"] == "2_or_more");
    let own: Vec<&Value> = own.collect();
    let form = report["rule"]["form"].as_str().unwrap();
    let told = &report["errors_as_the_rule_s_own_report_has_them"];
    let told = told.as_array().unwrap();
    assert_eq!(told.len(), own.len());
    for (told, own) in told.iter().zip(own) {
        assert_eq!((&told["m"], &told["options"]), (&own["m"], &own["options"]));
        assert_eq!(told["shared"], own[form]);
    }

    assert_eq!(ran(&WhatIfArgs::Later(asked(&place, "three", 3))).0, 0);
    let read = |folder: &str| fs::read(place.path(folder).join("later.json")).unwrap();
    assert!(read("later") == read("three"));
}

#[test]
fn a_file_that_is_no_chosen_rule_is_refused_before_a_day_is_read() {
    let place = Place::new();
    let refused = later(&asked(&place, "later", 1), &small()).unwrap_err();
    assert!(refused.contains("rule.json: no rule"), "{refused}");
    assert!(!place.path("later").exists());
}

#[test]
fn later_names_its_folders_and_a_rule_and_may_ask_for_finer_steps() {
    let of = |more: &str| {
        let asked = format!(
            "later --candles /c --admin /a.json --out /o --commit {COMMIT} --threads 1 {more}"
        );
        parse_whatif(asked.split_whitespace().map(String::from))
    };
    let folders = crate::cli_whatif::Folders {
        candles: PathBuf::from("/c"),
        admin: PathBuf::from("/a.json"),
        out: PathBuf::from("/o"),
        commit: COMMIT.to_string(),
        threads: 1,
    };
    let expected = LaterArgs {
        folders,
        rule: PathBuf::from("/r.json"),
        finer: true,
        ceiling: false,
    };
    let asked = of("--finer --rule /r.json");
    assert_eq!(asked, Ok(WhatIfArgs::Later(expected.clone())));
    let ceiling = LaterArgs {
        finer: false,
        ceiling: true,
        ..expected
    };
    let asked = of("--rule /r.json --ceiling");
    assert_eq!(asked, Ok(WhatIfArgs::Later(ceiling)));
    assert_eq!(of(""), Err(UsageError::MissingWhatIfFlag("--rule")));
    let other = "--rule /r.json --underlying NIFTY";
    let unknown = UsageError::UnknownFlag("--underlying".to_string());
    assert_eq!(of(other), Err(unknown));
}
