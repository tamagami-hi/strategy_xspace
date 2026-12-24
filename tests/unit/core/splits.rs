use super::*;
use time::macros::date;

fn split(kind: SplitKind, new_shares: i32, old_shares: i32) -> StockSplit {
    StockSplit {
        id: 1,
        symbol: "TECHM".into(),
        first_day: date!(2026 - 11 - 30),
        new_shares,
        old_shares,
        kind: Some(kind),
        confirmed: true,
    }
}

#[test]
fn a_bonus_is_named_by_the_shares_given_and_a_split_by_the_shares_it_makes() {
    let words = |kind, new, old| split(kind, new, old).words();
    assert_eq!(words(SplitKind::Bonus, 2, 1), "1:1 bonus of 2026-11-30");
    assert_eq!(words(SplitKind::Bonus, 5, 4), "1:4 bonus of 2026-11-30");
    let twentyfold = words(SplitKind::Split, 20, 1);
    assert_eq!(twentyfold, "20-for-1 split of 2026-11-30");
    let joined = words(SplitKind::Split, 1, 10);
    assert_eq!(joined, "1-for-10 split of 2026-11-30");
    let unknown = StockSplit {
        kind: None,
        ..split(SplitKind::Split, 2, 1)
    };
    assert_eq!(unknown.words(), "2-for-1 split or bonus of 2026-11-30");
}

#[test]
fn a_row_is_written_and_read_back_whole() {
    let row = split(SplitKind::Bonus, 5, 4);
    let text = serde_json::to_string(&row).unwrap();
    assert_eq!(
        text,
        r#"{"id":1,"symbol":"TECHM","first_day":"2026-11-30","new_shares":5,"old_shares":4,"kind":"bonus","confirmed":true}"#
    );
    assert_eq!(serde_json::from_str::<StockSplit>(&text).unwrap(), row);
    for kind in [SplitKind::Split, SplitKind::Bonus] {
        assert_eq!(SplitKind::from_name(kind.name()), Some(kind));
    }
    assert_eq!(SplitKind::from_name("merger"), None);
}
