use super::*;
use crate::splits::{SplitEvent, SplitKind};
use time::macros::date;

const FIRST: Date = date!(2019 - 09 - 19);
const SECOND: Date = date!(2025 - 08 - 26);

fn split(first_day: Date) -> StockSplit {
    StockSplit {
        id: 1,
        symbol: "HDFCBANK".into(),
        first_day,
        new_shares: 2,
        old_shares: 1,
        kind: Some(SplitKind::Split),
        confirmed: true,
        event: None,
    }
}

fn days(from: Date, to: Date, days: u32, new_shares: i64, first_day: Option<Date>) -> ScaledDays {
    ScaledDays {
        from,
        to,
        days,
        new_shares,
        old_shares: 1,
        first_day,
    }
}

fn traded(times: i64, through: Option<Date>) -> AsTraded {
    let mut traded = AsTraded::of_price(times, 1).unwrap();
    traded.through = through;
    traded
}

#[test]
fn days_on_one_factor_are_one_stretch_and_a_change_begins_another() {
    let scales = BTreeMap::from([
        (date!(2019 - 08 - 01), traded(4, Some(SECOND))),
        (date!(2019 - 08 - 02), traded(4, Some(SECOND))),
        (date!(2019 - 10 - 01), traded(2, Some(SECOND))),
        (date!(2025 - 08 - 01), traded(1, None)),
    ]);
    let found = scaled_days(&scales);
    let august = days(
        date!(2019 - 08 - 01),
        date!(2019 - 08 - 02),
        2,
        4,
        Some(SECOND),
    );
    let october = date!(2019 - 10 - 01);
    let held = date!(2025 - 08 - 01);
    let expected = [
        august,
        days(october, october, 1, 2, Some(SECOND)),
        days(held, held, 1, 1, None),
    ];
    assert_eq!(found, expected);
    let on = |date| ScaledDays::traded_on(&found, date).map(|traded| traded.ratio());
    assert_eq!(on(date!(2019 - 08 - 02)), Some((4, 1)));
    assert_eq!(on(october), Some((2, 1)));
    assert_eq!(on(date!(2019 - 08 - 03)), None);
}

#[test]
fn a_label_names_the_factor_its_days_and_every_split_in_it() {
    let rows = [split(FIRST), split(SECOND)];
    let early = date!(2019 - 08 - 01);
    let late = date!(2020 - 08 - 01);
    let scales = [
        days(early, early, 1, 4, Some(SECOND)),
        days(late, late, 7, 2, Some(SECOND)),
        days(SECOND, SECOND, 3, 1, None),
        days(late, date!(2021 - 08 - 01), 5, 2, Some(SECOND)),
    ];
    let said = "HDFCBANK's share prices are put back as traded on";
    let labels = [
        format!(
            "{said} 1 day: × 4, before its 2-for-1 split of 2019-09-19 and its 2-for-1 split of 2025-08-26"
        ),
        format!("{said} 12 days: × 2, before its 2-for-1 split of 2025-08-26"),
    ];
    assert_eq!(scale_labels(&rows, &scales), labels);
    let rights = StockSplit {
        event: Some(SplitEvent::Rights),
        ..split(SECOND)
    };
    let label = &scale_labels(&[rights], &scales[1..2])[0];
    assert!(label.ends_with("× 2, before its rights issue of 2025-08-26"));
}

#[test]
fn a_factor_reads_as_a_plain_number() {
    let shown = [
        (2, 1),
        (4, 3),
        (13_317, 5_000),
        (10, 1),
        (1_031_476, 1_000_000),
    ];
    let texts = shown.map(|(new, old)| times_text(new, old));
    assert_eq!(texts, ["× 2", "× 1.3333", "× 2.6634", "× 10", "× 1.0315"]);
}

#[test]
fn a_stretch_is_written_with_its_split_s_day_and_without_one_when_the_file_was_kept() {
    let on = date!(2024 - 09 - 20);
    let text = |days: &ScaledDays| serde_json::to_string(days).unwrap();
    let put_back = days(on, on, 1, 2, Some(date!(2024 - 10 - 28)));
    let written = r#"{"from":"2024-09-20","to":"2024-09-20","days":1,"new_shares":2,"old_shares":1,"first_day":"2024-10-28"}"#;
    assert_eq!(text(&put_back), written);
    assert_eq!(
        serde_json::from_str::<ScaledDays>(written).unwrap(),
        put_back
    );
    let kept = days(on, on, 1, 1, None);
    assert!(text(&kept).ends_with(r#""old_shares":1}"#));
    assert_eq!(
        serde_json::from_str::<ScaledDays>(&text(&kept)).unwrap(),
        kept
    );
}
