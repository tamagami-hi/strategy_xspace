use super::*;
use crate::check_whatif::tests::{COMMIT, Place, ran, ran_with, remembers_every_day_alike, small};
use crate::cli_whatif::WhatIfArgs;
use ssp_core::whatif::clock::LeastDays;
use ssp_core::whatif::days::Index;
use std::fs;

#[test]
fn the_proof_of_time_reads_the_free_days_with_0_or_1_left_and_opens_no_lock() {
    let place = Place::new();
    let (code, said) = place.time("time", 1);
    assert_eq!(code, 0, "{said}");
    let written = ["time.csv", "time.json", "time_every_day_alike.csv"];
    assert_eq!(place.listed("time"), written);
    let report = place.json("time/time.json");
    assert_eq!(report["commit"], COMMIT);
    assert_eq!(report["days"], json!({"0": 3, "1": 2}));
    assert_eq!(
        (&said["days"], &said["rule_used"]),
        (&json!(5), &report["rule_used"])
    );
    let rows = ssp_core::whatif::lock::sha256_hex(&fs::read(place.path("admin.json")).unwrap());
    assert_eq!(report["inputs"]["admin_sha256"], *rows);
    assert_eq!(report["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(report["clock"]["days"], 16);
    remembers_every_day_alike(&report);
    assert_eq!(report["files_skipped"], json!({}));
    assert_eq!(
        report["left_out"][0]["dates"],
        json!(["2021-01-01", "2021-01-04", "2025-01-01"])
    );
    assert_eq!(report["left_out"][0]["reason"], "day_not_held");
    assert_eq!(report["first"], "2020-12-30");
    assert_eq!(report["last"], "2025-01-02");
    let left_out = report["left_out"].as_array().unwrap();
    let locked = left_out
        .iter()
        .any(|row| row["first"].as_str().unwrap().starts_with("2024"));
    assert!(!locked, "{left_out:?}");
    let parts = report["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 24);
    for figure in ["back_where_it_was", "over_many_days"] {
        let counts = said["outcomes"][figure].as_object().unwrap().values();
        let counted: u64 = counts.map(|count| count.as_u64().unwrap()).sum();
        assert_eq!(counted, 12, "one outcome a part of the rule in use");
    }
    let second = report["parts_with_drift"].as_array().unwrap();
    let judged = |parts: &[Value]| -> u64 {
        let days = parts.iter().map(|part| part["days"].as_u64().unwrap());
        days.max().unwrap()
    };
    assert_eq!(second.len(), 24);
    assert!(judged(second) > 0);
    assert!(
        judged(second) < judged(parts),
        "the first year has no drift"
    );
    let drifts = report["time_and_drift"].as_array().unwrap();
    assert!(!drifts.is_empty());
    let years: Vec<i64> = drifts
        .iter()
        .map(|row| row["year"].as_i64().unwrap())
        .collect();
    assert!(!years.contains(&2020), "no year stands before the first");
    assert_eq!(said["taken"], report["taken"]);
    let days = parts.iter().map(|part| part["days"].as_u64().unwrap());
    assert!(days.clone().max().unwrap() > 0);
    let text = fs::read_to_string(place.path("time/time.csv")).unwrap();
    let days_of = |rows: &Value, count: &str| -> u64 {
        let rows = rows.as_array().unwrap().iter();
        let rows = rows.filter(|row| row["rule"] != "k");
        rows.map(|row| row[count].as_u64().unwrap()).sum()
    };
    let rows = days_of(&report["parts"], "days")
        + days_of(&report["parts_with_drift"], "days")
        + days_of(&report["still_hours"], "hours");
    assert!(
        rows > 0 && text.lines().count() as u64 == 1 + rows,
        "{text}"
    );
    assert_eq!(place.time("time", 1).0, 1, "it stands already");
    assert_eq!(place.time("three", 3).0, 0);
    for name in place.listed("time") {
        let read = |folder: &str| fs::read(place.path(folder).join(&name)).unwrap();
        assert!(read("time") == read("three"), "{name}");
    }
}

#[test]
fn the_proof_of_time_is_refused_where_a_measuring_is() {
    let place = Place::new();
    let refused = |change: &dyn Fn(&mut crate::cli_whatif::Folders)| {
        let mut args = TimeArgs {
            folders: place.folders("time", 1),
            underlying: Index::Nifty,
            bends: None,
            finer: false,
        };
        change(&mut args.folders);
        timed(&args, &small()).unwrap_err()
    };
    let gone = refused(&|folders| folders.candles = "/no/such/candles".into());
    assert_eq!(gone, "--candles names no folder: /no/such/candles");
    fs::create_dir(place.path("candles")).unwrap();
    let inside = refused(&|folders| {
        folders.candles = place.path("candles");
        folders.out = folders.candles.join("time");
    });
    assert!(inside.contains("which is only read"), "{inside}");
}

#[test]
fn finer_steps_of_the_drift_are_named_and_else_nothing_is_said_of_them() {
    let place = Place::new();
    let finer = TimeArgs {
        folders: place.folders("finer", 1),
        underlying: Index::Nifty,
        bends: None,
        finer: true,
    };
    assert_eq!(place.time("time", 1).0, 0);
    assert_eq!(timed(&finer, &small()).unwrap().0, 0);
    let steps = |file: &str| place.json(file).get(DRIFT_APART).cloned();
    assert_eq!(steps("finer/time.json"), Some(json!(0.01)));
    assert_eq!(steps("time/time.json"), None);
}

impl Place {
    pub(crate) fn time_with_bends(&self, out: &str, threads: usize) -> (u8, Value) {
        ran(&WhatIfArgs::Time(TimeArgs {
            folders: self.folders(out, threads),
            underlying: Index::Nifty,
            bends: Some(self.path("bend.json")),
            finer: false,
        }))
    }
}

#[test]
fn the_usual_smile_is_judged_beside_and_changes_nothing_else() {
    let place = Place::new();
    crate::check_whatif_bent::tests::report(&place);
    assert_eq!(place.time("time", 1).0, 0);
    let (code, said) = place.time_with_bends("bent", 1);
    assert_eq!(code, 0, "{said}");
    let (today, mut report) = (place.json("time/time.json"), place.json("bent/time.json"));
    let given = fs::read(place.path("bend.json")).unwrap();
    let sha256 = report.as_object_mut().unwrap().remove("bends_sha256");
    assert_eq!(
        sha256,
        Some(json!(ssp_core::whatif::lock::sha256_hex(&given)))
    );
    let judged = report.as_object_mut().unwrap().remove(WITH_THE_BEND);
    let judged = judged.unwrap();
    assert_eq!(said[WITH_THE_BEND], judged["answer"]);
    let beside = report["every_day_alike"].as_object_mut().unwrap();
    let alike = beside.remove(WITH_THE_BEND).unwrap();
    assert_eq!(said["every_day_alike"][WITH_THE_BEND], alike["answer"]);
    let parts = judged["parts"].as_array().unwrap();
    let days = parts.iter().map(|part| part["days"].as_u64().unwrap());
    assert!(days.clone().max().unwrap() > 0, "{judged}");
    let years = parts
        .iter()
        .flat_map(|part| part["years"].as_array().unwrap());
    let mut years = years.map(|year| &year["year"]);
    assert!(years.all(|year| *year != 2020), "nothing usual before it");
    let missed = report["missed"].as_object_mut().unwrap();
    missed.retain(|reason, _| !reason.starts_with("with_the_bend_"));
    let missed = report["every_day_alike"]["missed"].as_object_mut().unwrap();
    missed.retain(|reason, _| !reason.starts_with("with_the_bend_"));
    assert_eq!(report, today);
    let rows = |folder: &str| fs::read_to_string(place.path(folder).join("time.csv")).unwrap();
    let is_new = |row: &&str| row.contains(",with_the_bend_") || row.contains(",on_the_same_");
    let (bent, plain) = (rows("bent"), rows("time"));
    assert!(bent.lines().any(|row| is_new(&row)));
    assert!(bent.lines().filter(|row| !is_new(row)).eq(plain.lines()));
    assert_eq!(place.time_with_bends("three", 3).0, 0);
    assert!(rows("three") == bent);
}

#[test]
fn without_index_hours_no_time_is_proven_and_nothing_is_written() {
    let place = Place::new();
    place.write_admin("2030-01-01");
    assert_eq!(place.time("time", 1).0, 1);
    assert!(!place.path("time").exists());
}

#[test]
fn the_clock_that_chooses_and_the_one_that_does_not_are_told_side_by_side() {
    let place = Place::new();
    let least = small();
    let choosing = Least {
        clock_days: LeastDays {
            scored: 3,
            ..least.clock_days
        },
        ..small()
    };
    let (code, said) = ran_with(&place.times("chose", 1, Index::Nifty), &choosing);
    assert_eq!(code, 0, "{said}");
    assert_eq!(place.time("alike", 1).0, 0);
    let (chose, alike) = (place.json("chose/time.json"), place.json("alike/time.json"));
    let tried = chose["clock"]["memory"].as_array().unwrap();
    assert!(tried.iter().any(|year| year["days_scored"] != json!(0)));
    let beside = &chose["every_day_alike"];
    for told in [
        "parts",
        "parts_with_drift",
        "taken",
        "days",
        "time_and_drift",
    ] {
        assert_eq!(beside[told], alike[told], "{told}");
        assert_eq!(alike["every_day_alike"][told], alike[told], "{told}");
    }
    let read = |file: &str| fs::read(place.path(file)).unwrap();
    let every = read("alike/time_every_day_alike.csv");
    assert!(read("chose/time_every_day_alike.csv") == every);
    assert!(read("alike/time.csv") == every);
    let parts = alike["clocks"]["parts"].as_array().unwrap();
    assert_eq!(
        (parts.len(), &alike["clocks"]["rule"]),
        (12, &alike["rule_used"])
    );
    for part in parts {
        assert_eq!(part["days_apart"], 0, "one clock: {part}");
        assert_eq!(part["against_every_day_alike"], "not_known");
    }
    let told = said["clocks"].as_array().unwrap();
    assert_eq!(told.len(), 12);
    for (told, part) in told
        .iter()
        .zip(chose["clocks"]["parts"].as_array().unwrap())
    {
        for (name, value) in told.as_object().unwrap() {
            assert_eq!(value, &part[name], "{name}");
        }
        assert_eq!(told.as_object().unwrap().len(), 5);
    }
    assert_eq!(said["every_day_alike"]["taken"], alike["taken"]);
}

#[test]
fn banknifty_is_proven_on_its_own_days_with_a_clock_from_its_own_minutes() {
    let place = Place::new();
    let (code, said) = ran(&place.times("bank", 1, Index::Banknifty));
    assert_eq!((code, &said["days"]), (0, &json!(4)), "{said}");
    let report = place.json("bank/time.json");
    assert_eq!(report["underlying"], "BANKNIFTY");
    assert_eq!(report["clock_made_from"], "BANKNIFTY");
    assert_eq!(report["days"], json!({"0": 2, "1": 2}));
    assert_eq!(report["clock"]["days"], 12);
    assert_eq!(
        (&report["first"], &report["last"]),
        (&json!("2020-12-30"), &json!("2021-01-07"))
    );
    assert_eq!(place.time("nifty", 1).0, 0);
    let nifty = place.json("nifty/time.json");
    assert_eq!(nifty["clock_made_from"], "NIFTY");
    assert_ne!(nifty["inputs"], report["inputs"]);
}
