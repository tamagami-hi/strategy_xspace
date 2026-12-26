use super::*;
use crate::whatif::bends::bends_of;
use crate::whatif::bends::tests::{judged, market};
use crate::whatif::bends_made::made;
use crate::whatif::bends_mean::by_the_mean;
use crate::whatif::numbers::Numbers;
use time::Date;

fn found() -> (Vec<BendsOfDay>, Vec<YearsBend>) {
    let days = judged(market(0.5, 0.0));
    let days: Vec<BendsOfDay> = days.iter().map(|day| bends_of(day, 900, false)).collect();
    let trading: Vec<Date> = days.iter().map(|day| day.date).collect();
    let years = made(&days, &trading, &numbers());
    (days, years)
}

fn numbers() -> Numbers {
    Numbers {
        least_days: 4,
        redraws: 20,
        ..Numbers::plan()
    }
}

#[test]
fn the_report_names_the_number_of_each_year_every_slice_apart_and_the_answer() {
    let (days, years) = found();
    let report = bend_json(&days, &years, &by_the_mean(&days, &numbers()));
    assert_eq!(report["asked"]["answer"], "not_known");
    assert_eq!(report["asked"]["years"], json!([2023, 2025, 2026]));
    let mean = &report["by_the_mean"][0];
    assert_eq!((&mean["year"], &mean["days"]), (&json!(2024), &json!(12)));
    assert!(
        (mean["number"].as_f64().unwrap() - 0.5).abs() < 0.05,
        "{mean}"
    );
    assert_eq!(mean["with_0_left"]["days"], 6);
    assert_eq!(mean["inside"], true);
    let year = &report["years"][0];
    assert_eq!(
        (&year["year"], &year["memory"]),
        (&json!(2024), &json!("all_alike"))
    );
    let rows = year["rows"].as_array().unwrap();
    let named: Vec<&str> = rows.iter().map(|row| row["of"].as_str().unwrap()).collect();
    let every = Slice::ALL
        .into_iter()
        .filter(|slice| *slice != Slice::Night);
    assert_eq!(named, every.map(Slice::name).collect::<Vec<&str>>());
    assert_eq!(rows[0]["number"], year["number"]);
    assert_eq!(rows[0]["days"], 12);
    assert_eq!(year["with_each_memory"]["all_alike"], year["number"]);
    let expiry = rows.iter().find(|row| row["of"] == "0_days_left").unwrap();
    assert_eq!(expiry["days"], 6);
    let scatters = report["scatter_of_a_strike"].as_array().unwrap();
    let named: Vec<(&Value, &Value, &Value)> = scatters
        .iter()
        .map(|row| (&row["days_left"], &row["year"], &row["days"]))
        .collect();
    let (none, year) = (json!(null), json!(2023));
    let (nought, one, six) = (json!(0), json!(1), json!(6));
    assert_eq!(
        named,
        [
            (&nought, &none, &six),
            (&nought, &year, &six),
            (&one, &none, &six),
            (&one, &year, &six)
        ]
    );
    assert!(scatters[0]["median"].as_f64().unwrap() < 0.01);
}

#[test]
fn every_day_and_slice_has_a_line_with_its_own_best_number() {
    let (days, _) = found();
    let text = bend_csv(&days, false);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        "date,days_left,scatter_of_a_strike,of,best_number,missed_with_0,missed_with_the_best"
    );
    let first: Vec<&str> = lines[1].split(',').collect();
    let scatter = format!("{:.6}", days[0].scatter.unwrap());
    let expected = [&days[0].date.to_string()[..], "1", &scatter, "every_pair"];
    assert_eq!(first[..4], expected);
    let [own, with_0, best] = [4, 5, 6].map(|at: usize| first[at].parse::<f64>().unwrap());
    assert!((own - 0.5).abs() < 0.11 && best < with_0, "{first:?}");
    let slices = |day: &BendsOfDay| {
        let held = Slice::ALL
            .into_iter()
            .filter(|slice| day.errors(*slice).is_some());
        held.count()
    };
    assert_eq!(lines.len(), 1 + days.iter().map(slices).sum::<usize>());
}
