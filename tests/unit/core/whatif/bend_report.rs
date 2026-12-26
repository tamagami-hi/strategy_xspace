use super::*;
use crate::whatif::bends::bends_of;
use crate::whatif::bends::tests::{judged, market};
use crate::whatif::bends_made::made;
use crate::whatif::numbers::Numbers;
use time::Date;

fn found() -> (Vec<BendsOfDay>, Vec<YearsBend>) {
    let days = judged(market(0.5, 0.0));
    let days: Vec<BendsOfDay> = days.iter().map(|day| bends_of(day, 900)).collect();
    let trading: Vec<Date> = days.iter().map(|day| day.date).collect();
    let numbers = Numbers {
        least_days: 4,
        redraws: 20,
        ..Numbers::plan()
    };
    let years = made(&days, &trading, &numbers);
    (days, years)
}

#[test]
fn the_report_names_the_number_of_each_year_every_slice_apart_and_the_answer() {
    let (days, years) = found();
    let report = bend_json(&days, &years);
    assert_eq!(report["asked"]["answer"], "not_known");
    assert_eq!(report["asked"]["years"], json!([2023, 2025, 2026]));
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
}

#[test]
fn every_day_and_slice_has_a_line_with_its_own_best_number() {
    let (days, _) = found();
    let text = bend_csv(&days);
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(
        lines[0],
        "date,days_left,of,best_number,missed_with_0,missed_with_the_best"
    );
    let first: Vec<&str> = lines[1].split(',').collect();
    assert_eq!(
        first[..3],
        [&days[0].date.to_string()[..], "1", "every_pair"]
    );
    let [own, with_0, best] = [3, 4, 5].map(|at: usize| first[at].parse::<f64>().unwrap());
    assert!((own - 0.5).abs() < 0.11 && best < with_0, "{first:?}");
    let slices = |day: &BendsOfDay| {
        let held = Slice::ALL
            .into_iter()
            .filter(|slice| day.errors(*slice).is_some());
        held.count()
    };
    assert_eq!(lines.len(), 1 + days.iter().map(slices).sum::<usize>());
}
