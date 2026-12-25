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
        event: None,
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

#[test]
fn a_rights_issue_and_a_demerger_are_named_as_what_they_are() {
    let with = |event| StockSplit {
        event: Some(event),
        ..split(SplitKind::Split, 13_317, 5_000)
    };
    let (rights, demerger) = (with(SplitEvent::Rights), with(SplitEvent::Demerger));
    assert_eq!(rights.words(), "rights issue of 2026-11-30");
    assert_eq!(demerger.words(), "demerger of 2026-11-30");
    assert_eq!(demerger.kind_words(), "demerger");
    for event in [SplitEvent::Rights, SplitEvent::Demerger] {
        assert_eq!(SplitEvent::from_name(event.name()), Some(event));
    }
    assert_eq!(SplitEvent::from_name("split"), None);
}

#[test]
fn a_demerger_is_written_so_that_release_1_10_0_reads_a_split() {
    #[derive(serde::Deserialize)]
    struct Before {
        new_shares: i32,
        old_shares: i32,
        kind: Option<SplitKind>,
        confirmed: bool,
    }
    let row = StockSplit {
        event: Some(SplitEvent::Demerger),
        ..split(SplitKind::Split, 13_317, 5_000)
    };
    let text = serde_json::to_string(&row).unwrap();
    assert!(text.ends_with(r#""kind":"split","confirmed":true,"event":"demerger"}"#));
    assert_eq!(serde_json::from_str::<StockSplit>(&text).unwrap(), row);
    let before: Before = serde_json::from_str(&text).unwrap();
    assert_eq!((before.new_shares, before.old_shares), (13_317, 5_000));
    assert_eq!(
        (before.kind, before.confirmed),
        (Some(SplitKind::Split), true)
    );
}
