use super::*;
use crate::results::json::write_json;
use crate::whatif::answered::tests::method;

fn holds() -> HoldsAt {
    HoldsAt {
        tested: vec![30, 60, 90, 150],
        shares: vec![30, 60, 90, 150],
        banks: vec![30, 90, 150],
    }
}

fn offered() -> Offered {
    Offered::of((Index::Nifty, method(), "a1"), 1_402, holds())
}

#[test]
fn a_minute_is_offered_between_two_tested_starts_that_hold_and_stand_half_an_hour_apart() {
    let offered = offered();
    let shares = |from: usize| offered.holds(false, from);
    assert!([30, 31, 59, 60, 75, 90, 150].into_iter().all(shares));
    let not = [0, 29, 91, 120, 149, 151, 300];
    assert!(!not.into_iter().any(shares));
    let banks = |from: usize| offered.holds(true, from);
    assert!(banks(150), "tested with no start half an hour away");
    assert!(
        ![30, 31, 59, 60, 61, 89, 90].into_iter().any(banks),
        "a start that holds beside one that does not is one minute by itself"
    );
}

#[test]
fn what_another_method_or_index_has_passed_offers_nothing_and_a_file_of_no_check_is_named() {
    let folder = tempfile::tempdir().unwrap();
    let read = |method: Method| Offered::read(folder.path(), Index::Nifty, method);
    assert_eq!(read(method()), Ok(None));
    let path = folder.path().join(OFFERED_FILE);
    let write = |held: &Offered| write_json(&path, held).unwrap();
    write(&offered());
    assert_eq!(read(method()), Ok(Some(offered())));
    let other = Method {
        whole: !method().whole,
        ..method()
    };
    assert_eq!(read(other), Ok(None));
    let of_a_bank = Offered {
        underlying: "BANKNIFTY".to_string(),
        ..offered()
    };
    write(&of_a_bank);
    assert_eq!(read(method()), Ok(None));
    for text in [b"{".to_vec(), serde_json::to_vec(&offered()).unwrap()] {
        fs::write(&path, text).unwrap();
        assert!(read(method()).unwrap_err().contains(OFFERED_FILE));
    }
}
