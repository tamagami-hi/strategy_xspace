use super::*;
use crate::whatif::decay::tests::true_market;
use crate::whatif::decay::{Part, Strikes};

#[test]
fn the_report_gives_every_part_its_outcome_and_the_still_hours_apart() {
    let report = decay_json(true_market(), 50);
    assert_eq!(report["days"], json!({"0": 6, "1": 6}));
    assert_eq!(report["first"], "2023-03-01");
    let parts = report["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 32);
    let by_m = parts.iter().filter(|part| part["rule"] == "m");
    let trusted = by_m.filter(|part| part["outcome"] == "trusted");
    assert_eq!(trusted.count(), 15, "all but the one no strike reaches");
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
    let real: f64 = real.map(|sums| sums.lost).sum();
    assert!((still.iter().map(lost).sum::<f64>() - real).abs() < 1e-9);
    let why = report["about_still_hours"].as_str().unwrap();
    assert!(why.contains("not judged"));
}

#[test]
fn a_row_holds_one_part_of_one_day_and_a_still_hour_says_that_it_is_one() {
    let text = decay_csv(&true_market()[..1]);
    let lines: Vec<&str> = text.lines().collect();
    let names = lines[0].split(',').count();
    assert!(lines.iter().all(|line| line.split(',').count() == names));
    assert_eq!(lines.len(), 1 + 4 * 2 + 3 * 2);
    assert!(lines[1].starts_with("2023-03-01,1,09:30_to_11:20,at_the_money,2,"));
    let still = lines.iter().filter(|line| line.contains("still_hour_"));
    assert_eq!(still.count(), 6);
}

#[test]
fn every_figure_of_a_row_stands_under_its_own_name() {
    let day = &true_market()[1];
    let sums = day.parts[&(Part::Morning, Strikes::AtTheMoney)];
    let text = decay_csv(std::slice::from_ref(day));
    let row = |line: usize| -> Vec<&str> { text.lines().nth(line).unwrap().split(',').collect() };
    let read = |name: &str| {
        let at = row(0).iter().position(|held| *held == name).unwrap();
        row(1)[at].parse::<f64>().unwrap()
    };
    let [errors, time, traded] = [sums.errors, sums.time, sums.as_traded];
    for (name, held) in [
        ("options", f64::from(sums.options)),
        ("time_value", sums.time_value),
        ("premium_lost", sums.lost),
        ("forward_moved", sums.movement),
        ("lean", sums.lean),
        ("real_less_m", errors[0]),
        ("time_by_m", time[0]),
        ("same_contract_m", traded[0]),
        ("real_less_k", errors[1]),
        ("time_by_k", time[1]),
        ("same_contract_k", traded[1]),
    ] {
        assert!((read(name) - held).abs() < 1e-4, "{name}");
    }
}
