use super::*;
use crate::clock::unix_second;
use time::macros::{date, time};

const DAY: Date = date!(2026 - 08 - 20);

fn lists() -> WeightLists {
    let row = |date: Date, symbol: &str, weight: f64| (date, symbol.to_string(), weight);
    WeightLists::of([
        row(date!(2026 - 04 - 27), "HDFCBANK", 0.12),
        row(date!(2026 - 04 - 27), "RELIANCE", 0.09),
        row(date!(2026 - 04 - 27), "ICICIBANK", 0.08),
        row(date!(2026 - 04 - 27), "INFY", 0.05),
        row(date!(2026 - 04 - 27), "TCS", 0.04),
        row(date!(2026 - 04 - 27), "SBIN", 0.03),
        row(date!(2026 - 08 - 19), "RELIANCE", 0.11),
        row(date!(2026 - 08 - 19), "HDFCBANK", 0.10),
        row(date!(2026 - 08 - 19), "ITC", 0.02),
    ])
}

#[test]
fn a_day_takes_the_last_list_before_it_and_none_that_is_too_old() {
    let lists = lists();
    let first = |date: Date| lists.on(date).map(|weights| weights["HDFCBANK"]);
    assert_eq!(first(date!(2026 - 04 - 27)), None);
    assert_eq!(first(date!(2026 - 04 - 28)), Some(0.12));
    assert_eq!(first(date!(2026 - 08 - 19)), Some(0.12));
    assert_eq!(first(DAY), Some(0.10));
    assert_eq!(first(date!(2027 - 04 - 16)), Some(0.10));
    assert_eq!(first(date!(2027 - 04 - 17)), None);
}

#[test]
fn the_movers_are_every_share_that_was_ever_among_the_five_and_the_banks() {
    let lists = lists();
    let names = [
        "HDFCBANK",
        "ICICIBANK",
        "INFY",
        "ITC",
        "RELIANCE",
        "TCS",
        BANKS,
    ];
    assert_eq!(lists.movers(), names);
    let five = heaviest(lists.on(date!(2026 - 05 - 04)).unwrap());
    assert_eq!(five, ["HDFCBANK", "RELIANCE", "ICICIBANK", "INFY", "TCS"]);
}

fn hours() -> Hours {
    let open = unix_second(DAY, time!(09:15));
    Hours {
        open,
        close: open + 3 * MINUTE,
    }
}

fn closes(opened: f64, closes: [Option<f64>; 3]) -> Minutes {
    let open = hours().open;
    let ends = (1..).map(|at: u64| open + at * MINUTE);
    let held = ends
        .zip(closes)
        .filter_map(|(at, close)| Some((at, close?)));
    Minutes::of_closes(held).opening(Some((open, opened)))
}

fn levels(mover: &str, weights: &Weights, held: &Closes) -> (Option<f64>, Vec<Option<f64>>) {
    let rows = minutes_of(mover, (DAY, hours()), Some(weights), held);
    let minutes: Vec<u16> = rows.iter().map(|row| row.minute).collect();
    assert_eq!(minutes, [555, 556, 557, 558]);
    assert!(rows.iter().all(|row| row.date == DAY));
    let weight = rows[0].weight;
    assert!(rows.iter().all(|row| row.weight == weight));
    (weight, rows.iter().map(|row| row.level).collect())
}

#[test]
fn a_share_moves_by_its_own_closes_and_the_banks_by_their_weighed_mean() {
    let weights = Weights::from([
        ("HDFCBANK".to_string(), 0.12),
        ("SBIN".to_string(), 0.04),
        ("INFY".to_string(), 0.05),
    ]);
    let whole = |by: f64| {
        closes(
            200.0,
            [Some(200.0 * by), Some(200.0), Some(200.0 * by * by)],
        )
    };
    let mut held = Closes::from([
        ("HDFCBANK".to_string(), whole(1.01)),
        ("SBIN".to_string(), whole(0.97)),
        (
            "INFY".to_string(),
            closes(90.0, [Some(91.0), None, Some(92.0)]),
        ),
    ]);
    let (weight, infy) = levels("INFY", &weights, &held);
    assert_eq!(weight, Some(0.05));
    let by = |level: Option<f64>| level.map(|level| (level * 0.9).round());
    assert_eq!(
        infy.iter().map(|level| by(*level)).collect::<Vec<_>>(),
        [Some(90.0), Some(91.0), None, Some(92.0)]
    );
    let (weight, banks) = levels(BANKS, &weights, &held);
    assert!((weight.unwrap() - 0.16).abs() < 1e-12);
    let by_hand = 100.0 * (0.75 * 1.01_f64.ln() + 0.25 * 0.97_f64.ln()).exp();
    let near = |one: Option<f64>, other: f64| (one.unwrap() - other).abs() < 1e-9;
    assert!(near(banks[0], 100.0) && near(banks[1], by_hand) && near(banks[2], 100.0));
    held.remove("SBIN");
    let (_, banks) = levels(BANKS, &weights, &held);
    assert_eq!(banks, [None; 4]);
    assert_eq!(levels("TCS", &weights, &held), (None, vec![None; 4]));
    let unlisted = minutes_of("HDFCBANK", (DAY, hours()), None, &held);
    assert!(unlisted[1].weight.is_none() && unlisted[1].level.is_some());
}
