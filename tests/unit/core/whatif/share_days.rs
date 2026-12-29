use super::*;
use crate::candles::support::{candle_fixtures, copied};
use crate::whatif::held::tests::{rows, what_if};
use crate::whatif::shares::BANKS;
use time::macros::date;

#[path = "shares_lent.rs"]
pub(crate) mod lent;

#[test]
fn the_free_days_alone_are_read_and_a_day_without_its_file_is_named() {
    let root = copied(&what_if());
    let given = [
        date!(2020 - 12 - 29),
        date!(2020 - 12 - 30),
        date!(2021 - 01 - 05),
        date!(2024 - 01 - 04),
    ];
    lent::lend_shares(&candle_fixtures().join("YEAR"), root.path(), &given);
    let row = |symbol: &str, weight: f64| (date!(2020 - 11 - 27), symbol.to_string(), weight);
    let lists = WeightLists::of([
        row("RELIANCE", 0.11),
        row("TCS", 0.05),
        row("HDFCBANK", 0.1),
    ]);
    let names = Names::from(
        [
            ("RELIANCE", "RELIANCE"),
            ("TCS", "GONE"),
            ("HDFCBANK", "M&M"),
        ]
        .map(|(name, held)| (name.to_string(), held.to_string())),
    );
    let held = rows();
    let read = |threads: usize| {
        let place = (root.path(), Index::Nifty);
        share_days(place, held.tables(), (&lists, &names), threads).unwrap()
    };
    let found = read(1);
    assert_eq!(found, read(3));
    assert!(found.days.contains(&given[0]) && found.days.contains(&given[2]));
    assert!(found.days.iter().all(|date| date.year() != 2024));
    let unread = found.left_out.iter().map(|(date, _)| *date);
    assert!(unread.clone().all(|date| !given.contains(&date)));
    assert!(unread.clone().any(|date| date == date!(2021 - 01 - 06)));
    let of = |mover: &str| &found.movers[mover];
    let named: Vec<&String> = found.movers.keys().collect();
    assert_eq!(named, ["HDFCBANK", "RELIANCE", "TCS", BANKS]);
    assert_eq!(of("RELIANCE").len(), found.days.len() * 376);
    assert!(of("RELIANCE").iter().all(|row| row.level.is_some()));
    assert!(
        of("TCS")
            .iter()
            .all(|row| row.level.is_none() && row.weight == Some(0.05))
    );
    let moved = |rows: &[MoverMinute]| rows[375].level.unwrap() / rows[0].level.unwrap();
    assert!((moved(of("HDFCBANK")) - moved(of(BANKS))).abs() < 1e-12);
    assert_eq!(of(BANKS)[0].level, Some(100.0));
}
