use super::*;

fn levels(version: Option<u64>) -> Published {
    Published {
        event: "levels",
        data: json!({}),
        version,
    }
}

#[test]
fn a_levels_event_the_record_sent_holds_is_held_and_a_newer_or_unversioned_one_is_not() {
    assert!(held_already(&levels(Some(3)), 3));
    assert!(held_already(&levels(Some(1)), 3));
    assert!(!held_already(&levels(Some(4)), 3));
    assert!(!held_already(&levels(None), 3));
    assert!(!held_already(&levels(Some(1)), 0));
}
