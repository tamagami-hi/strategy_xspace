use super::*;
use crate::whatif::decay::Part;
use crate::whatif::decay::tests::{drifting_market, true_market};
use crate::whatif::span::{Strikes, Sums};
use std::collections::BTreeSet;

#[test]
fn the_report_gives_every_part_its_outcome_and_the_still_hours_apart() {
    let mut days = true_market().to_vec();
    let hours = days.iter_mut().flat_map(|day| day.still_hours.values_mut());
    hours.for_each(|sums| sums.clock = [1e9; 2]);
    let report = decay_json(&days, &[], 50);
    assert_eq!(report["days"], json!({"0": 10, "1": 10}));
    assert_eq!(report["first"], "2023-03-01");
    let parts = report["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 24);
    let by_m = parts.iter().filter(|part| part["rule"] == "m");
    for part in by_m {
        for figure in ["over_many_days", "back_where_it_was"] {
            assert_eq!(part[figure]["outcome"], "trusted", "{part}");
        }
        assert!(part["a_fall_adds"].is_number() && part["a_rise_adds"].is_number());
    }
    let figures = report["about_two_figures"].as_str().unwrap();
    assert!(figures.contains("over_many_days") && figures.contains("back_where_it_was"));
    let averaged = parts.iter().filter(|part| part["proves"] == "the_average");
    let averaged: Vec<&Value> = averaged.map(|part| &part["part"]).collect();
    assert_eq!(averaged, [&json!("15:00_to_the_last_minute"); 4]);
    let about = report["about_trusted"].as_str().unwrap();
    assert!(about.contains("rupees") && about.contains("does not say that the clock is right"));
    let traded = |part: &Value| part["options_traded_at_both"].as_u64().unwrap();
    assert!(parts.iter().map(traded).sum::<u64>() > 0);
    let first = &parts[0];
    assert_eq!(first["part"], "09:30_to_11:20");
    assert_eq!(
        (&first["days_left"], &first["rule"]),
        (&json!(0), &json!("m"))
    );
    assert_eq!(
        (&report["limit"], &report["redraws"]),
        (&json!(0.10), &json!(50))
    );
    assert!(["m", "k"].contains(&report["rule_used"].as_str().unwrap()));
    let still = report["still_hours"].as_array().unwrap();
    assert_eq!(still.len(), 2 * 3 * 2);
    let hours: u64 = still.iter().map(|row| row["hours"].as_u64().unwrap()).sum();
    let held: usize = true_market().iter().map(|day| day.still_hours.len()).sum();
    assert_eq!(hours as usize, held);
    let lost = |row: &Value| row["premium_lost"].as_f64().unwrap();
    let real = true_market()
        .iter()
        .flat_map(|day| day.still_hours.values());
    let real: f64 = real.map(|sums| sums.traded.lost).sum();
    assert!((still.iter().map(lost).sum::<f64>() - real).abs() < 1e-9);
    let clock = |row: &Value| row["time_by_m"].as_f64().unwrap();
    let theirs = days.iter().flat_map(|day| day.still_hours.values());
    let theirs: f64 = theirs.map(|sums| sums.traded.clock[0]).sum();
    assert!((still.iter().map(clock).sum::<f64>() - theirs).abs() < 1e-9);
    let why = report["about_still_hours"].as_str().unwrap();
    assert!(why.contains("not judged"));
}

#[test]
fn a_part_takes_the_drift_only_where_the_clock_alone_is_not_trusted_and_both_tries_are_named() {
    let of = |days: &[DecayOfDay], alone: &[Times]| {
        let report = decay_json(days, alone, 50);
        for name in ["parts", "parts_with_drift"] {
            assert_eq!(report[name].as_array().unwrap().len(), 24);
        }
        assert!(
            report["about_two_tries"]
                .as_str()
                .unwrap()
                .contains("two tries")
        );
        let taken = report["taken"].as_array().unwrap().clone();
        assert_eq!(taken.len(), 12);
        let by = |what: Value| taken.iter().filter(|part| part["by"] == what).count();
        let counts = [json!("clock"), json!("clock_and_drift"), Value::Null].map(by);
        (counts, report)
    };
    let still = of(true_market(), &[]);
    assert_eq!(
        (still.0, &still.1["time_and_drift"]),
        ([12, 0, 0], &json!([]))
    );
    let (counts, report) = of(&drifting_market(0.4), &[Times::alike(2023, (2, 40))]);
    assert_eq!(counts, [4, 6, 2]);
    let trusted = ["parts", "parts_with_drift"].map(|tried| {
        let rows = report[tried].as_array().unwrap().iter();
        let by_m = rows.filter(|row| row["rule"] == "m");
        by_m.filter(|row| row["back_where_it_was"]["outcome"] == "trusted")
            .count()
    });
    assert_eq!(trusted, [4, 10]);
    let rows = report["time_and_drift"].as_array().unwrap();
    assert_eq!(rows.len(), places().count());
    let (time, drift) = (&rows[0]["time"], &rows[0]["drift"]);
    assert_eq!((time, drift), (&json!(0.2), &json!(0.4)));
    assert_eq!(rows[0]["year"], 2023);
    assert_eq!(rows[0]["drift_inside"], true);
    assert_eq!(rows[0]["time_inside"], true);
}

#[test]
fn a_part_right_over_many_days_alone_is_taken_by_neither_try() {
    let bent = |least: f64| {
        let mut days = true_market().to_vec();
        let places = days.iter().flat_map(|day| day.parts.keys().copied());
        for place in places.collect::<BTreeSet<_>>() {
            let held = days.iter_mut().filter_map(|day| day.parts.get_mut(&place));
            let mut held: Vec<_> = held.collect();
            let square = |sums: &Sums| sums.clock[0] * sums.heights.powi(2);
            let clock: f64 = held.iter().map(|sums| sums.clock[0]).sum();
            let squares: f64 = held.iter().map(|sums| square(sums)).sum();
            for sums in &mut held {
                let error = least * (square(sums) * clock / squares - sums.clock[0]);
                sums.errors = [error; 2];
                sums.clock[1] = sums.clock[0];
            }
        }
        let report = decay_json(&days, &[], 200);
        for part in report["parts"].as_array().unwrap() {
            assert_eq!(part["over_many_days"]["outcome"], "trusted", "{part}");
            let rest = &part["back_where_it_was"];
            let off = rest["real_less_predicted_over_time"].as_f64().unwrap();
            assert!((off + least).abs() < 1e-6, "{part}");
            assert_eq!(rest["outcome"] == "failed", least > 0.1, "{part}");
        }
        report["taken"].as_array().unwrap().clone()
    };
    for (least, by) in [(0.09, json!("clock")), (0.11, Value::Null)] {
        let taken = bent(least);
        assert_eq!(taken.len(), 12);
        assert!(taken.iter().all(|part| part["by"] == by), "{taken:?}");
    }
}

#[test]
fn a_row_holds_one_part_of_one_day_and_a_still_hour_says_that_it_is_one() {
    let text = decay_csv(&true_market()[..1]);
    let lines: Vec<&str> = text.lines().collect();
    let names = lines[0].split(',').count();
    assert!(lines.iter().all(|line| line.split(',').count() == names));
    assert_eq!(lines.len(), 1 + 2 * 2 + 3 * 2);
    assert!(lines[1].starts_with("2023-03-01,1,09:30_to_the_close,at_the_money,2,"));
    let still = lines.iter().filter(|line| line.contains("still_hour_"));
    assert_eq!(still.count(), 6);
}

#[test]
fn every_figure_of_a_row_stands_under_its_own_name() {
    let mut day = true_market()[1].clone();
    let sums = day
        .parts
        .get_mut(&(Part::Morning, Strikes::AtTheMoney))
        .unwrap();
    sums.clock = [71.5, 72.5];
    sums.traded.options = 1;
    sums.traded.clock = [73.5, 74.5];
    let sums = *sums;
    let text = decay_csv(std::slice::from_ref(&day));
    let row = |line: usize| -> Vec<&str> { text.lines().nth(line).unwrap().split(',').collect() };
    let read = |name: &str| {
        let at = row(0).iter().position(|held| *held == name).unwrap();
        row(1)[at].parse::<f64>().unwrap()
    };
    let [errors, time, clock] = [sums.errors, sums.time, sums.clock];
    let traded = sums.traded;
    for (name, held) in [
        ("options", f64::from(sums.options)),
        ("time_value", sums.time_value),
        ("traded_at_both", f64::from(traded.options)),
        ("premium_lost", traded.lost),
        ("forward_moved", sums.movement),
        ("heights_moved", sums.heights),
        ("lean", sums.lean),
        ("real_less_m", errors[0]),
        ("time_by_m", time[0]),
        ("clock_by_m", clock[0]),
        ("same_contract_m", traded.errors[0]),
        ("their_clock_m", traded.clock[0]),
        ("real_less_k", errors[1]),
        ("time_by_k", time[1]),
        ("clock_by_k", clock[1]),
        ("same_contract_k", traded.errors[1]),
        ("their_clock_k", traded.clock[1]),
    ] {
        assert!((read(name) - held).abs() < 1e-4, "{name}");
    }
}

#[test]
fn a_row_of_the_second_try_says_that_it_is_one() {
    let day = &drifting_market(0.4)[0];
    let text = decay_csv(std::slice::from_ref(day));
    let with_drift = text.lines().filter(|line| line.contains(",with_drift_"));
    assert_eq!(with_drift.count(), day.with_drift.len());
    assert_eq!(day.with_drift.len(), 2);
}
